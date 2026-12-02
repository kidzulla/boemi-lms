//! The student's exam (`docs/TRD.md` 6.2, 6.3, 6.5, 6.6, 6.8; ADR-03, ADR-05,
//! ADR-06). Rules enforced here, never in handlers:
//! - any room that is not `active` (or does not exist, or has a malformed
//!   code) answers the identical `404 ROOM_UNAVAILABLE` (FR-19);
//! - access is never restricted by class (ADR-06);
//! - `started_at` / `deadline_at` come from the server clock;
//! - the per-student order is drawn once and stored (FR-04);
//! - student DTOs are `StudentQuestion`/`StudentOption` (no `is_correct`) and
//!   no response carries a score (FR-30);
//! - every end of an attempt goes through `services::attempts::finalize_attempt`;
//! - (S6) only the newest `session_id` may act on an attempt
//!   (`SESSION_TAKEN_OVER`), focus violations are counted on the locked row
//!   and the one that reaches the room's limit submits with
//!   `focus_violation` (6.4, 6.13; ADR-19).

use std::collections::HashMap;

use boemi_domain::{
    ErrorCode,
    exam::{
        FOCUS_LIMIT_DEFAULT, QuestionLayout, ViolationDecision, active_violations, arrange, decide,
        validate_answer, within_deadline,
    },
    grading::SubmitReason,
    monitor::MonitorEventCause,
    rooms::RoomCode,
};
use boemi_infra::{
    SIGNED_URL_TTL_SECS,
    repos::{
        attempts::{self, AttemptRow, NewAttempt},
        questions, rooms,
    },
};
use rand::RngCore;
use serde_json::json;
use sqlx::PgTransaction;
use time::OffsetDateTime;
use uuid::Uuid;

use super::{
    admin::record,
    attempts::{FinalizeOutcome, finalize_attempt},
    media,
    monitor::publish_participant,
};
use crate::{
    auth::AuthUser,
    error::ApiError,
    routes::{
        exam::{StudentOption, StudentQuestion},
        student::{
            ExamAttemptResponse, ExamAttemptStatus, ExamRoomInfo, ExamSaveAnswerRequest,
            ExamSaveAnswerResponse, ExamSavedAnswer, ExamStateResponse, ExamSubmitResponse,
            ExamViolationRequest, ExamViolationResponse, ViolationOutcome,
        },
        teacher::RoomSubject,
    },
    state::AppState,
};

fn unavailable() -> ApiError {
    ApiError::new(ErrorCode::RoomUnavailable)
}

fn already_submitted() -> ApiError {
    ApiError::new(ErrorCode::AlreadySubmitted)
}

fn attempt_not_found() -> ApiError {
    ApiError::with_message(ErrorCode::NotFound, "Attempt tidak ditemukan")
}

fn parse_reason(reason: Option<&str>) -> Option<SubmitReason> {
    reason.and_then(|r| r.parse().ok())
}

fn count_u32(n: i64) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn room_lookup_allowed(state: &AppState, student_id: Uuid) -> Result<(), ApiError> {
    if state.room_lookup_limiter.check_key(&student_id).is_err() {
        return Err(ApiError::new(ErrorCode::RateLimited));
    }
    Ok(())
}

fn room_info_from(
    room: &rooms::StudentRoomRow,
    attempt: Option<&AttemptRow>,
    now: OffsetDateTime,
) -> ExamRoomInfo {
    let running = attempt.filter(|a| a.submitted_at.is_none());
    ExamRoomInfo {
        code: room.code.clone(),
        title: room.title.clone(),
        subject: RoomSubject {
            id: room.subject_id,
            name: room.subject_name.clone(),
        },
        teacher_name: room.teacher_name.clone(),
        opening_text: room.opening_text.clone(),
        question_count: u32::try_from(room.question_count).unwrap_or(0),
        duration_minutes: u32::try_from(room.duration_minutes).unwrap_or(0),
        attempt_in_progress: running.is_some(),
        max_focus_violations: super::rooms::focus_limit(room.max_focus_violations),
        deadline_at: running.map(|a| a.deadline_at),
        server_now: now,
    }
}

/// Room ID → active room, or the uniform `ROOM_UNAVAILABLE`.
async fn active_room(state: &AppState, code: &str) -> Result<rooms::StudentRoomRow, ApiError> {
    let Some(code) = RoomCode::parse(code) else {
        return Err(unavailable());
    };
    match rooms::find_by_code(&state.pool, code.as_str()).await? {
        Some(room) if room.status == "active" => Ok(room),
        _ => Err(unavailable()),
    }
}

/// `GET /student/rooms/{code}` (FR-18–FR-21).
pub async fn room_info(
    state: &AppState,
    user: &AuthUser,
    code: &str,
) -> Result<ExamRoomInfo, ApiError> {
    room_lookup_allowed(state, user.id)?;
    let room = active_room(state, code).await?;
    let now = OffsetDateTime::now_utc();
    let attempt = attempts::find_by_room_student(&state.pool, room.id, user.id).await?;
    if let Some(a) = &attempt {
        if a.submitted_at.is_some() {
            return Err(already_submitted());
        }
        if now > a.deadline_at {
            // Time ran out while the student was away (6.6): close it now.
            let mut tx = state.pool.begin().await?;
            finalize_attempt(&mut tx, a.id, SubmitReason::TimeUp, now).await?;
            tx.commit().await?;
            publish_participant(state, a.room_id, user.id, MonitorEventCause::Submitted).await;
            return Err(already_submitted());
        }
    }
    Ok(room_info_from(&room, attempt.as_ref(), now))
}

/// `POST /student/rooms/{code}/attempt` (`docs/TRD.md` 6.2): start or resume.
pub async fn start(
    state: &AppState,
    user: &AuthUser,
    code: &str,
) -> Result<ExamAttemptResponse, ApiError> {
    room_lookup_allowed(state, user.id)?;
    let Some(code) = RoomCode::parse(code) else {
        return Err(unavailable());
    };

    let mut tx = state.pool.begin().await?;
    let room = match rooms::share_lock_by_code(&mut tx, code.as_str()).await? {
        Some(room) if room.status == "active" => room,
        _ => return Err(unavailable()),
    };
    let now = OffsetDateTime::now_utc();
    let existing = attempts::find_by_room_student(&mut *tx, room.id, user.id).await?;

    let (attempt, created) = match existing {
        Some(a) if a.submitted_at.is_some() => return Err(already_submitted()),
        Some(a) if now > a.deadline_at => {
            finalize_attempt(&mut tx, a.id, SubmitReason::TimeUp, now).await?;
            tx.commit().await?;
            publish_participant(state, a.room_id, user.id, MonitorEventCause::Submitted).await;
            return Err(already_submitted());
        }
        Some(a) => (a, false),
        None => {
            let layout = question_layout(&mut tx, room.id).await?;
            // Scoped so the (non-Send) thread RNG is gone before the next await.
            let arrangement = {
                let mut rng = rand::rng();
                arrange(
                    &layout,
                    room.shuffle_questions,
                    room.shuffle_options,
                    &mut |n| usize::try_from(rng.next_u64() % n as u64).unwrap_or(0),
                )
            };
            let option_order: serde_json::Map<String, serde_json::Value> = arrangement
                .option_order
                .iter()
                .map(|(q, ids)| (q.to_string(), json!(ids)))
                .collect();
            let new = NewAttempt {
                id: Uuid::now_v7(),
                room_id: room.id,
                student_id: user.id,
                // Students always have a class via the admin API; a row edited
                // by hand still gets in (ADR-06) with a nil snapshot.
                class_id_snapshot: user.class_id.unwrap_or(Uuid::nil()),
                started_at: now,
                deadline_at: now + time::Duration::minutes(i64::from(room.duration_minutes)),
                total_questions: i32::try_from(layout.len()).unwrap_or(i32::MAX),
                question_order: &arrangement.question_order,
                option_order: serde_json::Value::Object(option_order),
                active_session_id: Uuid::now_v7(),
            };
            if attempts::insert_if_absent(&mut *tx, &new).await? {
                let row = attempts::find_by_room_student(&mut *tx, room.id, user.id)
                    .await?
                    .ok_or_else(attempt_not_found)?;
                (row, true)
            } else {
                // Lost a race against another request of the same student.
                let row = attempts::find_by_room_student(&mut *tx, room.id, user.id)
                    .await?
                    .ok_or_else(attempt_not_found)?;
                if row.submitted_at.is_some() {
                    return Err(already_submitted());
                }
                (row, false)
            }
        }
    };

    let session_id = if created {
        attempt.active_session_id
    } else {
        // New session on every start/resume: the previous tab or device is
        // locked out with `SESSION_TAKEN_OVER` (6.2 step 5).
        let id = Uuid::now_v7();
        attempts::set_active_session(&mut *tx, attempt.id, id).await?;
        id
    };
    record(
        &mut *tx,
        user.id,
        if created {
            "attempt.started"
        } else {
            "attempt.resumed"
        },
        "attempt",
        attempt.id,
        json!({ "room_id": room.id, "code": room.code, "deadline_at": attempt.deadline_at.to_string() }),
    )
    .await?;
    let saved = attempts::answers(&mut *tx, attempt.id).await?;
    let questions = student_questions(state, &mut tx, &attempt, now).await?;
    tx.commit().await?;
    let cause = if created {
        MonitorEventCause::Started
    } else {
        MonitorEventCause::Resumed
    };
    publish_participant(state, room.id, user.id, cause).await;

    Ok(ExamAttemptResponse {
        attempt_id: attempt.id,
        session_id,
        room: room_info_from(&room, Some(&attempt), now),
        started_at: attempt.started_at,
        deadline_at: attempt.deadline_at,
        server_now: now,
        image_urls_expire_at: now + time::Duration::seconds(SIGNED_URL_TTL_SECS),
        questions,
        answers: saved
            .into_iter()
            .map(|a| ExamSavedAnswer {
                question_id: a.question_id,
                option_id: a.option_id,
                client_seq: a.client_seq,
            })
            .collect(),
        violation_count: count_u32(i64::from(attempt.violation_count)),
        active_violation_count: active_violations(
            attempt.violation_count,
            attempt.violations_forgiven,
        ),
        amnesty_count: count_u32(i64::from(attempt.amnesty_count)),
        focus_blur_threshold_ms: state.config.focus_blur_threshold_ms,
    })
}

/// Teacher order of questions and options, the input to `exam::arrange`.
async fn question_layout(
    tx: &mut PgTransaction<'_>,
    room_id: Uuid,
) -> Result<Vec<QuestionLayout>, ApiError> {
    let qs = questions::list_for_room(&mut **tx, room_id).await?;
    let mut options: HashMap<Uuid, Vec<Uuid>> = HashMap::new();
    for o in questions::options_for_room(&mut **tx, room_id).await? {
        options.entry(o.question_id).or_default().push(o.id);
    }
    Ok(qs
        .into_iter()
        .map(|q| QuestionLayout {
            option_ids: options.remove(&q.id).unwrap_or_default(),
            id: q.id,
        })
        .collect())
}

fn stored_option_order(attempt: &AttemptRow) -> HashMap<Uuid, Vec<Uuid>> {
    attempt
        .option_order
        .as_object()
        .map(|m| {
            m.iter()
                .filter_map(|(q, ids)| {
                    let q: Uuid = q.parse().ok()?;
                    let ids = ids
                        .as_array()?
                        .iter()
                        .filter_map(|v| v.as_str()?.parse().ok())
                        .collect();
                    Some((q, ids))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Questions in the stored student order, mapped to the leak-free DTOs with
/// freshly signed image URLs.
async fn student_questions(
    state: &AppState,
    tx: &mut PgTransaction<'_>,
    attempt: &AttemptRow,
    now: OffsetDateTime,
) -> Result<Vec<StudentQuestion>, ApiError> {
    let mut by_id: HashMap<Uuid, questions::QuestionRow> =
        questions::list_for_room(&mut **tx, attempt.room_id)
            .await?
            .into_iter()
            .map(|q| (q.id, q))
            .collect();
    let mut options: HashMap<Uuid, questions::OptionRow> =
        questions::options_for_room(&mut **tx, attempt.room_id)
            .await?
            .into_iter()
            .map(|o| (o.id, o))
            .collect();
    let option_order = stored_option_order(attempt);

    let mut out = Vec::with_capacity(attempt.question_order.len());
    for (i, qid) in attempt.question_order.iter().enumerate() {
        let Some(q) = by_id.remove(qid) else {
            continue;
        };
        let opts = option_order
            .get(qid)
            .map(|ids| {
                ids.iter()
                    .filter_map(|oid| options.remove(oid))
                    .map(|o| StudentOption {
                        id: o.id,
                        body: o.body,
                        image_url: o
                            .image_key
                            .as_deref()
                            .map(|k| media::signed_url(state, k, now)),
                    })
                    .collect()
            })
            .unwrap_or_default();
        out.push(StudentQuestion {
            id: q.id,
            number: u32::try_from(i + 1).unwrap_or(u32::MAX),
            body: q.body,
            image_url: q
                .image_key
                .as_deref()
                .map(|k| media::signed_url(state, k, now)),
            options: opts,
        });
    }
    Ok(out)
}

/// Locks the attempt and checks ownership: `403` for another student's
/// attempt, `404` when it does not exist, and `409 SESSION_TAKEN_OVER` when
/// `X-Attempt-Session` is missing or is not the newest session (`docs/TRD.md`
/// 5, 6.2 step 5): the page that lost the session locks itself.
async fn lock_owned(
    tx: &mut PgTransaction<'_>,
    user: &AuthUser,
    attempt_id: Uuid,
    session: Option<Uuid>,
) -> Result<AttemptRow, ApiError> {
    let Some(attempt) = attempts::lock_full(tx, attempt_id).await? else {
        return Err(attempt_not_found());
    };
    if attempt.student_id != user.id {
        return Err(ApiError::new(ErrorCode::Forbidden));
    }
    if session != Some(attempt.active_session_id) {
        tracing::debug!(%attempt_id, "request from a stale attempt session");
        return Err(ApiError::new(ErrorCode::SessionTakenOver));
    }
    Ok(attempt)
}

/// The room was closed while this attempt was still open — the remainder of
/// a big close (`docs/TRD.md` 6.7) or a crash mid-close. Ends it now with
/// `room_closed` so the student sees "ujian ditutup" at once (PRD 8.3).
async fn ensure_room_open(
    tx: &mut PgTransaction<'_>,
    attempt: &AttemptRow,
    now: OffsetDateTime,
) -> Result<(), ApiError> {
    if rooms::status_of(&mut **tx, attempt.room_id)
        .await?
        .as_deref()
        == Some("closed")
    {
        finalize_attempt(tx, attempt.id, SubmitReason::RoomClosed, now).await?;
        return Err(ApiError::attempt_submitted(Some(SubmitReason::RoomClosed)));
    }
    Ok(())
}

/// `ATTEMPT_SUBMITTED` when the attempt already ended; when the room is
/// closed or the deadline (plus `grace_seconds`) has passed, ends it first
/// (`room_closed` / `time_up`).
async fn ensure_open(
    tx: &mut PgTransaction<'_>,
    attempt: &AttemptRow,
    now: OffsetDateTime,
    grace_seconds: u64,
) -> Result<(), ApiError> {
    if attempt.submitted_at.is_some() {
        return Err(ApiError::attempt_submitted(parse_reason(
            attempt.submit_reason.as_deref(),
        )));
    }
    ensure_room_open(tx, attempt, now).await?;
    if !within_deadline(now, attempt.deadline_at, grace_seconds) {
        finalize_attempt(tx, attempt.id, SubmitReason::TimeUp, now).await?;
        return Err(ApiError::attempt_submitted(Some(SubmitReason::TimeUp)));
    }
    Ok(())
}

/// After an `ensure_open` / `ensure_room_open` refusal has committed: when
/// the attempt was still open under the lock, the refusal just ended it
/// (`time_up` / `room_closed`), which monitors must see (6.11).
async fn publish_if_ended(state: &AppState, locked: &AttemptRow) {
    if locked.submitted_at.is_none() {
        publish_participant(
            state,
            locked.room_id,
            locked.student_id,
            MonitorEventCause::Submitted,
        )
        .await;
    }
}

/// `PUT /student/attempts/{id}/answers/{qid}` (`docs/TRD.md` 6.3).
pub async fn save_answer(
    state: &AppState,
    user: &AuthUser,
    attempt_id: Uuid,
    question_id: Uuid,
    session: Option<Uuid>,
    body: ExamSaveAnswerRequest,
) -> Result<ExamSaveAnswerResponse, ApiError> {
    if state.autosave_limiter.check_key(&attempt_id).is_err() {
        return Err(ApiError::new(ErrorCode::RateLimited));
    }
    let now = OffsetDateTime::now_utc();
    let mut tx = state.pool.begin().await?;
    let attempt = lock_owned(&mut tx, user, attempt_id, session).await?;
    if let Err(err) = ensure_open(&mut tx, &attempt, now, state.config.autosave_grace_seconds).await
    {
        tx.commit().await?;
        publish_if_ended(state, &attempt).await;
        return Err(err);
    }
    // A saved answer is not an event (`docs/TRD.md` 6.11): autosave stays
    // the cheapest path of the exam.
    validate_answer(
        &stored_option_order(&attempt),
        question_id,
        body.option_id,
        body.client_seq,
    )?;
    let applied = attempts::upsert_answer(
        &mut *tx,
        attempt.id,
        question_id,
        body.option_id,
        body.client_seq,
        now,
    )
    .await?;
    let stored = if applied {
        record(
            &mut *tx,
            user.id,
            "attempt.answer_saved",
            "attempt",
            attempt.id,
            json!({ "question_id": question_id, "option_id": body.option_id, "client_seq": body.client_seq }),
        )
        .await?;
        (body.option_id, body.client_seq)
    } else {
        attempts::answers(&mut *tx, attempt.id)
            .await?
            .into_iter()
            .find(|a| a.question_id == question_id)
            .map(|a| (a.option_id, a.client_seq))
            .unwrap_or((body.option_id, body.client_seq))
    };
    tx.commit().await?;
    Ok(ExamSaveAnswerResponse {
        question_id,
        option_id: stored.0,
        client_seq: stored.1,
        applied,
        server_now: now,
    })
}

/// `POST /student/attempts/{id}/submit` (FR-25): manual submit through the
/// single finalize path; `time_up` when the grace period has passed.
pub async fn submit(
    state: &AppState,
    user: &AuthUser,
    attempt_id: Uuid,
    session: Option<Uuid>,
) -> Result<ExamSubmitResponse, ApiError> {
    let now = OffsetDateTime::now_utc();
    let mut tx = state.pool.begin().await?;
    let attempt = lock_owned(&mut tx, user, attempt_id, session).await?;
    if attempt.submitted_at.is_some() {
        return Err(ApiError::attempt_submitted(parse_reason(
            attempt.submit_reason.as_deref(),
        )));
    }
    if let Err(err) = ensure_room_open(&mut tx, &attempt, now).await {
        tx.commit().await?;
        publish_if_ended(state, &attempt).await;
        return Err(err);
    }
    let reason = if within_deadline(
        now,
        attempt.deadline_at,
        state.config.autosave_grace_seconds,
    ) {
        SubmitReason::Manual
    } else {
        SubmitReason::TimeUp
    };
    let outcome = finalize_attempt(&mut tx, attempt.id, reason, now).await?;
    let answered = attempts::count_answers(&mut *tx, attempt.id).await?;
    tx.commit().await?;
    if let FinalizeOutcome::Finalized { .. } = outcome {
        publish_participant(
            state,
            attempt.room_id,
            user.id,
            MonitorEventCause::Submitted,
        )
        .await;
    }
    match outcome {
        FinalizeOutcome::Finalized { total, .. } => Ok(ExamSubmitResponse {
            attempt_id: attempt.id,
            submitted_at: now,
            submit_reason: reason,
            answered_count: count_u32(answered),
            total_questions: total,
        }),
        FinalizeOutcome::AlreadySubmitted => Err(ApiError::attempt_submitted(parse_reason(
            attempt.submit_reason.as_deref(),
        ))),
    }
}

/// `GET /student/attempts/{id}/state` (FR-24): resync point for the client
/// timer; a passed deadline ends the attempt with `time_up`.
pub async fn state(
    state: &AppState,
    user: &AuthUser,
    attempt_id: Uuid,
    session: Option<Uuid>,
) -> Result<ExamStateResponse, ApiError> {
    let now = OffsetDateTime::now_utc();
    let mut tx = state.pool.begin().await?;
    let mut attempt = lock_owned(&mut tx, user, attempt_id, session).await?;
    let mut ended_now = false;
    if attempt.submitted_at.is_none() {
        let ended = if rooms::status_of(&mut *tx, attempt.room_id)
            .await?
            .as_deref()
            == Some("closed")
        {
            Some(SubmitReason::RoomClosed)
        } else if now > attempt.deadline_at {
            Some(SubmitReason::TimeUp)
        } else {
            None
        };
        if let Some(reason) = ended {
            finalize_attempt(&mut tx, attempt.id, reason, now).await?;
            ended_now = true;
            attempt.submitted_at = Some(now);
            attempt.submit_reason = Some(reason.as_str().to_owned());
        }
    }
    let answered = attempts::count_answers(&mut *tx, attempt.id).await?;
    let limit = room_focus_limit(&mut tx, attempt.room_id).await?;
    tx.commit().await?;
    if ended_now {
        publish_participant(
            state,
            attempt.room_id,
            user.id,
            MonitorEventCause::Submitted,
        )
        .await;
    }
    let submitted = attempt.submitted_at.is_some();
    Ok(ExamStateResponse {
        attempt_id: attempt.id,
        status: if submitted {
            ExamAttemptStatus::Submitted
        } else {
            ExamAttemptStatus::InProgress
        },
        server_now: now,
        deadline_at: attempt.deadline_at,
        submit_reason: parse_reason(attempt.submit_reason.as_deref()),
        answered_count: count_u32(answered),
        total_questions: u32::try_from(attempt.total_questions).unwrap_or(0),
        violation_count: count_u32(i64::from(attempt.violation_count)),
        active_violation_count: active_violations(
            attempt.violation_count,
            attempt.violations_forgiven,
        ),
        max_focus_violations: limit,
        amnesty_count: count_u32(i64::from(attempt.amnesty_count)),
    })
}

/// The room's focus-violation limit as of this transaction (ADR-19,
/// `docs/TRD.md` 6.13). Read per request, never copied to the attempt, so a
/// raise by the teacher applies to students who are already working.
async fn room_focus_limit(tx: &mut PgTransaction<'_>, room_id: Uuid) -> Result<u32, ApiError> {
    Ok(rooms::focus_limit_of(&mut **tx, room_id)
        .await?
        .map_or(FOCUS_LIMIT_DEFAULT, super::rooms::focus_limit))
}

// ---------- S6: focus mode ----------

/// Records one violation row and bumps `violation_count` on the locked row;
/// returns the new total. The client's timestamp/duration only go to audit.
async fn count_violation(
    tx: &mut PgTransaction<'_>,
    actor_id: Uuid,
    attempt: &AttemptRow,
    body: &ExamViolationRequest,
    limit: u32,
    now: OffsetDateTime,
) -> Result<i32, ApiError> {
    let duration = body
        .duration_ms
        .map(|d| i32::try_from(d).unwrap_or(i32::MAX));
    attempts::insert_violation(
        &mut **tx,
        Uuid::now_v7(),
        attempt.id,
        body.kind.as_str(),
        now,
        duration,
    )
    .await?;
    let count = attempts::increment_violation_count(&mut **tx, attempt.id).await?;
    record(
        &mut **tx,
        actor_id,
        "attempt.violation",
        "attempt",
        attempt.id,
        json!({
            "kind": body.kind.as_str(),
            "violation_count": count,
            "active_violation_count": active_violations(count, attempt.violations_forgiven),
            "max_focus_violations": limit,
            "client_occurred_at": body.occurred_at.map(|t| t.to_string()),
            "duration_ms": duration,
        }),
    )
    .await?;
    Ok(count)
}

/// `POST /student/attempts/{id}/violations` (`docs/TRD.md` 6.4, PRD 8.1).
/// Everything happens on the `FOR UPDATE` row, so the violation that reaches
/// the room's limit and any other submit path never score twice.
pub async fn report_violation(
    state: &AppState,
    user: &AuthUser,
    attempt_id: Uuid,
    session: Option<Uuid>,
    body: ExamViolationRequest,
) -> Result<ExamViolationResponse, ApiError> {
    let now = OffsetDateTime::now_utc();
    let mut tx = state.pool.begin().await?;
    let attempt = lock_owned(&mut tx, user, attempt_id, session).await?;
    if let Err(err) = ensure_open(&mut tx, &attempt, now, state.config.autosave_grace_seconds).await
    {
        tx.commit().await?;
        publish_if_ended(state, &attempt).await;
        return Err(err);
    }
    let limit = room_focus_limit(&mut tx, attempt.room_id).await?;
    let (count, outcome, reason) = if body.kind.is_counted() {
        let count = count_violation(&mut tx, user.id, &attempt, &body, limit, now).await?;
        match decide(active_violations(count, attempt.violations_forgiven), limit) {
            ViolationDecision::Warn => (count, ViolationOutcome::Warning, None),
            ViolationDecision::Submit => {
                finalize_attempt(&mut tx, attempt.id, SubmitReason::FocusViolation, now).await?;
                (
                    count,
                    ViolationOutcome::Submitted,
                    Some(SubmitReason::FocusViolation),
                )
            }
        }
    } else {
        // `page_closed`: recorded for the teacher's recap only (PM decision
        // S6): a reload cannot be told apart from closing the tab, and PRD
        // 8.2 lets a disconnected student resume with the remaining time.
        let duration = body
            .duration_ms
            .map(|d| i32::try_from(d).unwrap_or(i32::MAX));
        attempts::insert_violation(
            &mut *tx,
            Uuid::now_v7(),
            attempt.id,
            body.kind.as_str(),
            now,
            duration,
        )
        .await?;
        record(
            &mut *tx,
            user.id,
            "attempt.page_closed",
            "attempt",
            attempt.id,
            json!({ "client_occurred_at": body.occurred_at.map(|t| t.to_string()) }),
        )
        .await?;
        (attempt.violation_count, ViolationOutcome::Recorded, None)
    };
    tx.commit().await?;
    let cause = match outcome {
        ViolationOutcome::Warning => MonitorEventCause::after_violation(false),
        ViolationOutcome::Submitted => MonitorEventCause::after_violation(true),
        ViolationOutcome::Recorded => MonitorEventCause::PageClosed,
    };
    publish_participant(state, attempt.room_id, user.id, cause).await;
    Ok(ExamViolationResponse {
        attempt_id: attempt.id,
        kind: body.kind,
        violation_count: count_u32(i64::from(count)),
        active_violation_count: active_violations(count, attempt.violations_forgiven),
        max_focus_violations: limit,
        outcome,
        submit_reason: reason,
        server_now: now,
    })
}
