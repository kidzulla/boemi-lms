//! Teacher rooms (FR-01–FR-10, FR-15, FR-39). Ownership
//! (`rooms.teacher_id = user.id`) is enforced here: another teacher's room
//! is `403 FORBIDDEN` (`docs/TRD.md` 12.1), a missing one `404 NOT_FOUND`.
//! S4 status transitions run inside one transaction on a `FOR UPDATE` row
//! (`docs/TRD.md` 6.1, 6.7); closing goes through `services::attempts`.

use std::collections::HashMap;

use boemi_domain::{
    ErrorCode, FieldError,
    exam::{
        FOCUS_LIMIT_DEFAULT, FOCUS_LIMIT_ONLY_UP_MESSAGE, FOCUS_LIMIT_RANGE_MESSAGE,
        FocusLimitChange, FocusLimitError, check_raise,
    },
    rooms::{
        QuestionReadiness, RoomCode, RoomInput, RoomStatus, check_ready, ensure_can_activate,
        ensure_can_close, ensure_can_deactivate, normalize_opening_text, room::TITLE_MAX_CHARS,
        validate_room,
    },
};
use boemi_infra::repos::{
    attempts, questions, rooms,
    teaching_assignments::{self, TeacherAssignmentRow},
};
use rand::RngCore;
use serde_json::json;
use sqlx::PgTransaction;
use time::OffsetDateTime;
use uuid::Uuid;

use super::{admin::record, attempts as attempt_service, media};
use crate::{
    error::ApiError,
    routes::{
        admin::{PageMeta, paging},
        exam::{StudentOption, StudentQuestion},
        teacher::{
            CreateRoomRequest, RoomClass, RoomItem, RoomListQuery, RoomListResponse, RoomProgress,
            RoomSubject, TeacherAssignment, TeacherAssignmentsResponse, UpdateRoomRequest,
            rooms::{CloseRoomResponse, PreviewResponse, PreviewRoom},
        },
    },
    state::AppState,
};

pub const ROOM_NOT_FOUND_MESSAGE: &str = "Room tidak ditemukan";
pub const SETTINGS_LOCKED_MESSAGE: &str = "Pengaturan room tidak bisa diubah setelah diaktifkan";
pub const FOCUS_LIMIT_NOT_ACTIVE_MESSAGE: &str =
    "Batas pelanggaran hanya bisa dinaikkan saat room aktif";

/// Stored limit as the API shows it; a value outside `u32` cannot happen
/// (database CHECK), so it falls back to the default.
pub(crate) fn focus_limit(stored: i32) -> u32 {
    u32::try_from(stored).unwrap_or(FOCUS_LIMIT_DEFAULT)
}
/// Attempts before giving up on a free Room ID (31^6 ≈ 887 million codes).
const CODE_ATTEMPTS: usize = 5;

pub(crate) fn not_found() -> ApiError {
    ApiError::with_message(ErrorCode::NotFound, ROOM_NOT_FOUND_MESSAGE)
}

/// `403` when the room belongs to someone else, `404` when it does not exist.
pub(crate) async fn missing_or_forbidden(state: &AppState, id: Uuid) -> ApiError {
    match rooms::owner_of(&state.pool, id).await {
        Ok(Some(_)) => ApiError::new(ErrorCode::Forbidden),
        Ok(None) => not_found(),
        Err(e) => e.into(),
    }
}

/// Ownership check for a locked row.
pub(crate) fn ensure_owner(lock: &rooms::RoomLock, teacher_id: Uuid) -> Result<(), ApiError> {
    if lock.teacher_id != teacher_id {
        return Err(ApiError::new(ErrorCode::Forbidden));
    }
    Ok(())
}

pub fn room_link(code: &str) -> String {
    format!("/r/{code}")
}

fn group_assignments(rows: Vec<TeacherAssignmentRow>) -> Vec<TeacherAssignment> {
    let mut items: Vec<TeacherAssignment> = Vec::new();
    for r in rows {
        let class = RoomClass {
            id: r.class_id,
            name: r.class_name,
            academic_year: r.academic_year,
        };
        match items.iter_mut().find(|a| a.subject.id == r.subject_id) {
            Some(a) => a.classes.push(class),
            None => items.push(TeacherAssignment {
                subject: RoomSubject {
                    id: r.subject_id,
                    name: r.subject_name,
                },
                classes: vec![class],
            }),
        }
    }
    items
}

pub async fn assignments(
    state: &AppState,
    teacher_id: Uuid,
) -> Result<TeacherAssignmentsResponse, ApiError> {
    let rows = teaching_assignments::for_teacher(&state.pool, teacher_id).await?;
    Ok(TeacherAssignmentsResponse {
        items: group_assignments(rows),
    })
}

fn to_item(row: rooms::RoomRow, target_classes: Vec<RoomClass>) -> RoomItem {
    let status = row
        .status
        .parse::<RoomStatus>()
        .unwrap_or(RoomStatus::Draft);
    RoomItem {
        id: row.id,
        link: room_link(&row.code),
        code: row.code,
        title: row.title,
        opening_text: row.opening_text,
        subject: RoomSubject {
            id: row.subject_id,
            name: row.subject_name,
        },
        target_classes,
        status,
        start_label_at: row.start_label_at,
        end_label_at: row.end_label_at,
        duration_minutes: u32::try_from(row.duration_minutes).unwrap_or(0),
        shuffle_questions: row.shuffle_questions,
        shuffle_options: row.shuffle_options,
        max_focus_violations: focus_limit(row.max_focus_violations),
        question_count: u32::try_from(row.question_count).unwrap_or(0),
        questions_editable: row.locked_at.is_none(),
        locked_at: row.locked_at,
        activated_at: row.activated_at,
        closed_at: row.closed_at,
        created_at: row.created_at,
        updated_at: row.updated_at,
        progress: RoomProgress {
            started: row.started,
            submitted: row.submitted,
            expected: row.expected,
            participants: row.participants,
        },
        average_score: row.average_score,
    }
}

async fn with_targets(
    state: &AppState,
    rows: Vec<rooms::RoomRow>,
) -> Result<Vec<RoomItem>, ApiError> {
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let mut targets: HashMap<Uuid, Vec<RoomClass>> = HashMap::new();
    for t in rooms::target_classes(&state.pool, &ids).await? {
        targets.entry(t.room_id).or_default().push(RoomClass {
            id: t.class_id,
            name: t.name,
            academic_year: t.academic_year,
        });
    }
    Ok(rows
        .into_iter()
        .map(|r| {
            let t = targets.remove(&r.id).unwrap_or_default();
            to_item(r, t)
        })
        .collect())
}

pub async fn list(
    state: &AppState,
    teacher_id: Uuid,
    query: RoomListQuery,
) -> Result<RoomListResponse, ApiError> {
    let (page, per_page) = paging(query.page, query.per_page);
    let status = query.status.map(RoomStatus::as_str);
    let total = rooms::count_for_teacher(&state.pool, teacher_id, status, query.subject_id).await?;
    let rows = rooms::select_for_teacher(
        &state.pool,
        teacher_id,
        status,
        query.subject_id,
        None,
        i64::from(per_page),
        i64::from((page - 1) * per_page),
    )
    .await?;
    Ok(RoomListResponse {
        items: with_targets(state, rows).await?,
        meta: PageMeta {
            page,
            per_page,
            total,
        },
    })
}

pub async fn get(state: &AppState, teacher_id: Uuid, id: Uuid) -> Result<RoomItem, ApiError> {
    let Some(row) = rooms::find_for_teacher(&state.pool, teacher_id, id).await? else {
        return Err(missing_or_forbidden(state, id).await);
    };
    let mut items = with_targets(state, vec![row]).await?;
    items.pop().ok_or_else(not_found)
}

/// Subject must be taught by this teacher; target classes must be among the
/// classes taught for that subject (`teaching_assignments`).
async fn check_assignment(
    state: &AppState,
    teacher_id: Uuid,
    subject_id: Uuid,
    target_class_ids: &[Uuid],
) -> Result<(), ApiError> {
    let rows = teaching_assignments::for_teacher(&state.pool, teacher_id).await?;
    let for_subject: Vec<Uuid> = rows
        .iter()
        .filter(|r| r.subject_id == subject_id)
        .map(|r| r.class_id)
        .collect();
    let mut fields = Vec::new();
    if for_subject.is_empty() {
        fields.push(FieldError::new(
            "subject_id",
            "Pilih mata pelajaran yang kamu ampu.",
        ));
    } else if target_class_ids.iter().any(|c| !for_subject.contains(c)) {
        fields.push(FieldError::new(
            "target_class_ids",
            "Pilih kelas yang kamu ampu untuk mata pelajaran ini.",
        ));
    }
    if fields.is_empty() {
        Ok(())
    } else {
        Err(boemi_domain::DomainError::validation(fields).into())
    }
}

fn random_byte() -> u8 {
    let mut b = [0u8; 1];
    rand::rng().fill_bytes(&mut b);
    b[0]
}

/// Everything of a new room except its id and Room ID.
struct RoomFields<'a> {
    teacher_id: Uuid,
    subject_id: Uuid,
    title: &'a str,
    opening_text: Option<&'a str>,
    start_label_at: Option<OffsetDateTime>,
    end_label_at: Option<OffsetDateTime>,
    duration_minutes: i32,
    shuffle_questions: bool,
    shuffle_options: bool,
    max_focus_violations: u32,
}

/// Opens a transaction and inserts the room with a fresh Room ID, retrying
/// on the (astronomically rare) `rooms_code_key` collision. A failed INSERT
/// aborts the Postgres transaction, so every attempt gets a new one.
async fn insert_with_fresh_code(
    state: &AppState,
    id: Uuid,
    f: &RoomFields<'_>,
) -> Result<(PgTransaction<'static>, String), ApiError> {
    for _ in 0..CODE_ATTEMPTS {
        let code = RoomCode::generate(random_byte);
        let mut tx = state.pool.begin().await?;
        let inserted = rooms::insert(
            &mut *tx,
            &rooms::NewRoom {
                id,
                teacher_id: f.teacher_id,
                subject_id: f.subject_id,
                code: code.as_str(),
                title: f.title,
                opening_text: f.opening_text,
                start_label_at: f.start_label_at,
                end_label_at: f.end_label_at,
                duration_minutes: f.duration_minutes,
                shuffle_questions: f.shuffle_questions,
                shuffle_options: f.shuffle_options,
                max_focus_violations: i32::try_from(f.max_focus_violations).unwrap_or(2),
            },
        )
        .await;
        match inserted {
            Ok(()) => return Ok((tx, code.as_str().to_owned())),
            Err(sqlx::Error::Database(db)) if db.constraint() == Some("rooms_code_key") => {
                tx.rollback().await?;
            }
            Err(e) => return Err(e.into()),
        }
    }
    tracing::error!("gagal mendapat Room ID unik setelah {CODE_ATTEMPTS} percobaan");
    Err(ApiError::new(ErrorCode::InternalError))
}

pub async fn create(
    state: &AppState,
    teacher_id: Uuid,
    body: CreateRoomRequest,
) -> Result<RoomItem, ApiError> {
    let title = body.title.trim().to_owned();
    let opening_text = normalize_opening_text(body.opening_text.as_deref());
    let max_focus_violations = body.max_focus_violations.unwrap_or(FOCUS_LIMIT_DEFAULT);
    validate_room(&RoomInput {
        title: &title,
        duration_minutes: body.duration_minutes,
        start_label_at: body.start_label_at,
        end_label_at: body.end_label_at,
        target_class_ids: &body.target_class_ids,
        opening_text: opening_text.as_deref(),
        max_focus_violations,
    })?;
    check_assignment(state, teacher_id, body.subject_id, &body.target_class_ids).await?;

    let id = Uuid::now_v7();
    let (mut tx, code) = insert_with_fresh_code(
        state,
        id,
        &RoomFields {
            teacher_id,
            subject_id: body.subject_id,
            title: &title,
            opening_text: opening_text.as_deref(),
            start_label_at: body.start_label_at,
            end_label_at: body.end_label_at,
            duration_minutes: i32::try_from(body.duration_minutes).unwrap_or(0),
            shuffle_questions: body.shuffle_questions,
            shuffle_options: body.shuffle_options,
            max_focus_violations,
        },
    )
    .await?;
    rooms::replace_target_classes(&mut tx, id, &body.target_class_ids).await?;
    record(
        &mut *tx,
        teacher_id,
        "room.created",
        "room",
        id,
        json!({ "code": code, "title": title, "subject_id": body.subject_id,
                "target_class_ids": body.target_class_ids,
                "max_focus_violations": max_focus_violations }),
    )
    .await?;
    tx.commit().await?;
    get(state, teacher_id, id).await
}

pub async fn update(
    state: &AppState,
    teacher_id: Uuid,
    id: Uuid,
    body: UpdateRoomRequest,
) -> Result<RoomItem, ApiError> {
    let current = get(state, teacher_id, id).await?;
    if current.status != RoomStatus::Draft {
        return Err(ApiError::with_message(
            ErrorCode::RoomLocked,
            SETTINGS_LOCKED_MESSAGE,
        ));
    }
    let title = body
        .title
        .map(|t| t.trim().to_owned())
        .unwrap_or_else(|| current.title.clone());
    let opening_text = match body.opening_text {
        Some(value) => normalize_opening_text(value.as_deref()),
        None => current.opening_text.clone(),
    };
    let subject_id = body.subject_id.unwrap_or(current.subject.id);
    let target_class_ids: Vec<Uuid> = body
        .target_class_ids
        .unwrap_or_else(|| current.target_classes.iter().map(|c| c.id).collect());
    let start_label_at = body.start_label_at.unwrap_or(current.start_label_at);
    let end_label_at = body.end_label_at.unwrap_or(current.end_label_at);
    let duration_minutes = body.duration_minutes.unwrap_or(current.duration_minutes);
    let shuffle_questions = body.shuffle_questions.unwrap_or(current.shuffle_questions);
    let shuffle_options = body.shuffle_options.unwrap_or(current.shuffle_options);
    let max_focus_violations = body
        .max_focus_violations
        .unwrap_or(current.max_focus_violations);

    validate_room(&RoomInput {
        title: &title,
        duration_minutes,
        start_label_at,
        end_label_at,
        target_class_ids: &target_class_ids,
        opening_text: opening_text.as_deref(),
        max_focus_violations,
    })?;
    check_assignment(state, teacher_id, subject_id, &target_class_ids).await?;

    let now = OffsetDateTime::now_utc();
    let mut tx = state.pool.begin().await?;
    // Re-check under lock: status may have changed since the read above.
    let locked = rooms::lock_room(&mut tx, id).await?.ok_or_else(not_found)?;
    ensure_owner(&locked, teacher_id)?;
    if locked.status != RoomStatus::Draft.as_str() {
        return Err(ApiError::with_message(
            ErrorCode::RoomLocked,
            SETTINGS_LOCKED_MESSAGE,
        ));
    }
    rooms::update_settings(
        &mut *tx,
        id,
        &rooms::RoomSettings {
            subject_id,
            title: &title,
            opening_text: opening_text.as_deref(),
            start_label_at,
            end_label_at,
            duration_minutes: i32::try_from(duration_minutes).unwrap_or(0),
            shuffle_questions,
            shuffle_options,
            max_focus_violations: i32::try_from(max_focus_violations).unwrap_or(2),
        },
        now,
    )
    .await?;
    rooms::replace_target_classes(&mut tx, id, &target_class_ids).await?;
    record(
        &mut *tx,
        teacher_id,
        "room.updated",
        "room",
        id,
        json!({ "title": title, "subject_id": subject_id, "target_class_ids": target_class_ids,
                "duration_minutes": duration_minutes,
                "max_focus_violations": max_focus_violations }),
    )
    .await?;
    tx.commit().await?;
    get(state, teacher_id, id).await
}

/// FR-15: the student DTO, built from the same rows the editor uses but
/// through structs that have no `is_correct` field.
pub async fn preview(
    state: &AppState,
    teacher_id: Uuid,
    id: Uuid,
) -> Result<PreviewResponse, ApiError> {
    let room = get(state, teacher_id, id).await?;
    let now = OffsetDateTime::now_utc();
    let qs = questions::list_for_room(&state.pool, id).await?;
    let mut options: HashMap<Uuid, Vec<StudentOption>> = HashMap::new();
    for o in questions::options_for_room(&state.pool, id).await? {
        options
            .entry(o.question_id)
            .or_default()
            .push(StudentOption {
                id: o.id,
                body: o.body,
                image_url: o
                    .image_key
                    .as_deref()
                    .map(|k| media::signed_url(state, k, now)),
            });
    }
    let questions = qs
        .into_iter()
        .enumerate()
        .map(|(i, q)| StudentQuestion {
            id: q.id,
            number: u32::try_from(i + 1).unwrap_or(u32::MAX),
            body: q.body,
            image_url: q
                .image_key
                .as_deref()
                .map(|k| media::signed_url(state, k, now)),
            options: options.remove(&q.id).unwrap_or_default(),
        })
        .collect::<Vec<_>>();
    Ok(PreviewResponse {
        room: PreviewRoom {
            id: room.id,
            title: room.title,
            subject: room.subject,
            opening_text: room.opening_text,
            target_classes: room.target_classes,
            start_label_at: room.start_label_at,
            end_label_at: room.end_label_at,
            duration_minutes: room.duration_minutes,
            question_count: u32::try_from(questions.len()).unwrap_or(0),
            shuffle_questions: room.shuffle_questions,
            shuffle_options: room.shuffle_options,
            max_focus_violations: room.max_focus_violations,
        },
        questions,
    })
}

// ---------- S4: status transitions & duplication ----------

/// Locks the room row for a status change and checks ownership.
async fn lock_owned(
    tx: &mut PgTransaction<'_>,
    teacher_id: Uuid,
    id: Uuid,
) -> Result<(rooms::RoomLock, RoomStatus), ApiError> {
    let locked = rooms::lock_room(tx, id).await?.ok_or_else(not_found)?;
    ensure_owner(&locked, teacher_id)?;
    let status = locked
        .status
        .parse::<RoomStatus>()
        .map_err(|_| ApiError::new(ErrorCode::InternalError))?;
    Ok((locked, status))
}

/// Draf → Aktif (`docs/TRD.md` 6.1): lock, FR-06 readiness, stamp
/// `activated_at` and (first time only) `locked_at`, audit.
pub async fn activate(state: &AppState, teacher_id: Uuid, id: Uuid) -> Result<RoomItem, ApiError> {
    let now = OffsetDateTime::now_utc();
    let mut tx = state.pool.begin().await?;
    let (_, status) = lock_owned(&mut tx, teacher_id, id).await?;
    ensure_can_activate(status)?;
    let readiness: Vec<QuestionReadiness> = questions::readiness_for_room(&mut *tx, id)
        .await?
        .into_iter()
        .map(|r| QuestionReadiness {
            id: r.id,
            position: u32::try_from(r.position).unwrap_or(0),
            option_count: usize::try_from(r.option_count).unwrap_or(0),
            correct_count: usize::try_from(r.correct_count).unwrap_or(0),
        })
        .collect();
    check_ready(&readiness, &state.room_limits).map_err(ApiError::room_not_ready)?;
    rooms::activate(&mut *tx, id, now).await?;
    record(
        &mut *tx,
        teacher_id,
        "room.activated",
        "room",
        id,
        json!({ "question_count": readiness.len() }),
    )
    .await?;
    tx.commit().await?;
    get(state, teacher_id, id).await
}

/// Aktif → Draf while no student has started (PRD 8.3). `locked_at` is
/// kept: questions stay frozen once the room has ever been active (FR-07).
pub async fn deactivate(
    state: &AppState,
    teacher_id: Uuid,
    id: Uuid,
) -> Result<RoomItem, ApiError> {
    let now = OffsetDateTime::now_utc();
    let mut tx = state.pool.begin().await?;
    let (_, status) = lock_owned(&mut tx, teacher_id, id).await?;
    let attempt_count = attempts::count_for_room(&mut *tx, id).await?;
    ensure_can_deactivate(status, attempt_count)?;
    rooms::deactivate(&mut *tx, id, now).await?;
    record(
        &mut *tx,
        teacher_id,
        "room.deactivated",
        "room",
        id,
        json!({}),
    )
    .await?;
    tx.commit().await?;
    get(state, teacher_id, id).await
}

/// Aktif → Ditutup (`docs/TRD.md` 6.7) through the single submit path:
/// `services::attempts::close_room` finalizes every running attempt with
/// `room_closed` and writes the `room.closed` audit entry.
pub async fn close(
    state: &AppState,
    teacher_id: Uuid,
    id: Uuid,
) -> Result<CloseRoomResponse, ApiError> {
    let now = OffsetDateTime::now_utc();
    let mut tx = state.pool.begin().await?;
    let (_, status) = lock_owned(&mut tx, teacher_id, id).await?;
    ensure_can_close(status)?;
    let outcome =
        attempt_service::close_room(&mut tx, id, Some(teacher_id), "teacher_closed", now).await?;
    tx.commit().await?;
    if outcome.pending > 0 {
        attempt_service::spawn_finalize_closed_rooms(state);
    }
    let room = get(state, teacher_id, id).await?;
    // After commit (S13, 6.11): dashboards reload this room once, then stop.
    super::monitor::publish_room_closed(state, id, &room.code, now);
    Ok(CloseRoomResponse {
        room,
        attempts_finalized: outcome.finalized,
        attempts_pending: outcome.pending,
    })
}

/// `PUT /teacher/rooms/{id}/focus-limit` (FR-69, ADR-19, `docs/TRD.md` 6.13):
/// only while the room is Aktif, and only upwards. Lowering it could end the
/// attempt of a student who made no new violation. The new limit applies to
/// running attempts at once because `report_violation` reads it per request.
pub async fn raise_focus_limit(
    state: &AppState,
    teacher_id: Uuid,
    id: Uuid,
    requested: u32,
) -> Result<RoomItem, ApiError> {
    let now = OffsetDateTime::now_utc();
    let mut tx = state.pool.begin().await?;
    let (locked, status) = lock_owned(&mut tx, teacher_id, id).await?;
    if status != RoomStatus::Active {
        return Err(ApiError::with_message(
            ErrorCode::RoomLocked,
            FOCUS_LIMIT_NOT_ACTIVE_MESSAGE,
        ));
    }
    let current = focus_limit(locked.max_focus_violations);
    match check_raise(current, requested) {
        Err(FocusLimitError::OutOfRange) => {
            return Err(ApiError::field(
                "max_focus_violations",
                FOCUS_LIMIT_RANGE_MESSAGE,
            ));
        }
        Err(FocusLimitError::Lowered) => {
            return Err(ApiError::field(
                "max_focus_violations",
                FOCUS_LIMIT_ONLY_UP_MESSAGE,
            ));
        }
        Ok(FocusLimitChange::Unchanged) => {
            tx.rollback().await?;
            return get(state, teacher_id, id).await;
        }
        Ok(FocusLimitChange::Raise) => {}
    }
    rooms::set_focus_limit(&mut *tx, id, i32::try_from(requested).unwrap_or(2), now).await?;
    record(
        &mut *tx,
        teacher_id,
        "room.focus_limit_changed",
        "room",
        id,
        json!({ "from": current, "to": requested }),
    )
    .await?;
    tx.commit().await?;
    // After commit (6.11): every row of this room depends on the limit, so
    // dashboards get a fresh snapshot.
    super::monitor::publish_room_updated(state, id);
    get(state, teacher_id, id).await
}

pub const COPY_SUFFIX: &str = " (salinan)";

/// `"{title} (salinan)"`, trimmed so the result still fits `TITLE_MAX_CHARS`.
pub fn copy_title(title: &str) -> String {
    let suffix_len = COPY_SUFFIX.chars().count();
    let keep = TITLE_MAX_CHARS.saturating_sub(suffix_len);
    let base: String = title.trim().chars().take(keep).collect();
    format!("{}{COPY_SUFFIX}", base.trim_end())
}

/// FR-10: a Draf copy with a new Room ID. Settings, target classes,
/// questions, options, keys and image keys are copied; `images` rows are
/// content-addressed, so keys are referenced again rather than re-uploaded.
pub async fn duplicate(state: &AppState, teacher_id: Uuid, id: Uuid) -> Result<RoomItem, ApiError> {
    let source = get(state, teacher_id, id).await?;
    let target_class_ids: Vec<Uuid> = source.target_classes.iter().map(|c| c.id).collect();
    let title = copy_title(&source.title);
    validate_room(&RoomInput {
        title: &title,
        duration_minutes: source.duration_minutes,
        start_label_at: source.start_label_at,
        end_label_at: source.end_label_at,
        target_class_ids: &target_class_ids,
        opening_text: source.opening_text.as_deref(),
        max_focus_violations: source.max_focus_violations,
    })?;
    // The teacher may have lost the subject/classes since the source was made.
    check_assignment(state, teacher_id, source.subject.id, &target_class_ids).await?;

    let now = OffsetDateTime::now_utc();
    let new_id = Uuid::now_v7();
    let (mut tx, code) = insert_with_fresh_code(
        state,
        new_id,
        &RoomFields {
            teacher_id,
            subject_id: source.subject.id,
            title: &title,
            opening_text: source.opening_text.as_deref(),
            start_label_at: source.start_label_at,
            end_label_at: source.end_label_at,
            duration_minutes: i32::try_from(source.duration_minutes).unwrap_or(0),
            shuffle_questions: source.shuffle_questions,
            shuffle_options: source.shuffle_options,
            max_focus_violations: source.max_focus_violations,
        },
    )
    .await?;
    rooms::replace_target_classes(&mut tx, new_id, &target_class_ids).await?;

    let qs = questions::list_for_room(&mut *tx, id).await?;
    let mut options: HashMap<Uuid, Vec<questions::OptionRow>> = HashMap::new();
    for o in questions::options_for_room(&mut *tx, id).await? {
        options.entry(o.question_id).or_default().push(o);
    }
    let count = i32::try_from(qs.len()).unwrap_or(i32::MAX);
    for q in qs {
        let qid = Uuid::now_v7();
        questions::insert(
            &mut *tx,
            &questions::NewQuestion {
                id: qid,
                room_id: new_id,
                position: q.position,
                body: &q.body,
                image_key: q.image_key.as_deref(),
            },
        )
        .await?;
        for o in options.remove(&q.id).unwrap_or_default() {
            questions::insert_option(
                &mut *tx,
                &questions::NewOption {
                    id: Uuid::now_v7(),
                    question_id: qid,
                    position: o.position,
                    body: o.body.as_deref(),
                    image_key: o.image_key.as_deref(),
                    is_correct: o.is_correct,
                },
            )
            .await?;
        }
    }
    rooms::set_question_count(&mut *tx, new_id, count, now).await?;
    record(
        &mut *tx,
        teacher_id,
        "room.duplicated",
        "room",
        new_id,
        json!({ "source_room_id": id, "code": code, "title": title, "question_count": count }),
    )
    .await?;
    tx.commit().await?;
    get(state, teacher_id, new_id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_title_appends_suffix_within_limit() {
        assert_eq!(copy_title("UH 1"), "UH 1 (salinan)");
        let long = "x".repeat(TITLE_MAX_CHARS);
        let copied = copy_title(&long);
        assert_eq!(copied.chars().count(), TITLE_MAX_CHARS);
        assert!(copied.ends_with(COPY_SUFFIX));
    }
}
