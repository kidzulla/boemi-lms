//! The single submit path (CLAUDE.md): every way an attempt ends — manual,
//! time up, the focus violation that reaches the room's limit, room closed —
//! goes through
//! [`finalize_attempt`], which is idempotent thanks to `SELECT … FOR UPDATE`
//! (`docs/TRD.md` 6.5). S2 needs it to close the active rooms of a teacher
//! being deactivated; S5/S6 reuse it for the other paths; S7 makes closing a
//! big room batched (6.7) with a background remainder.

use boemi_domain::{
    ErrorCode,
    exam::{AmnestyFacts, AmnestyKind, active_violations, amnesty_eligibility},
    grading::{SubmitReason, score},
    monitor::MonitorEventCause,
};
use boemi_infra::repos::{attempts, audit, rooms};
use serde_json::json;
use sqlx::{PgPool, PgTransaction};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    error::ApiError,
    routes::teacher::rooms::{AmnestyOutcome, AmnestyResponse},
    state::AppState,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FinalizeOutcome {
    /// Scored and stamped in this call.
    Finalized { score: u8, correct: u32, total: u32 },
    /// Already submitted earlier; nothing changed (idempotent).
    AlreadySubmitted,
}

/// Locks the attempt row, scores the saved answers, and stamps
/// `submitted_at`/`submit_reason`. Calling it twice is harmless.
pub async fn finalize_attempt(
    tx: &mut PgTransaction<'_>,
    attempt_id: Uuid,
    reason: SubmitReason,
    now: OffsetDateTime,
) -> Result<FinalizeOutcome, ApiError> {
    let Some(locked) = attempts::lock(tx, attempt_id).await? else {
        return Err(ApiError::with_message(
            boemi_domain::ErrorCode::NotFound,
            "Attempt tidak ditemukan",
        ));
    };
    if locked.submitted_at.is_some() {
        return Ok(FinalizeOutcome::AlreadySubmitted);
    }
    let correct = attempts::count_correct(&mut **tx, attempt_id).await?;
    let correct = u32::try_from(correct).unwrap_or(0);
    let total = u32::try_from(locked.total_questions).unwrap_or(0);
    let pct = score(correct, total);
    attempts::finalize(
        &mut **tx,
        attempt_id,
        now,
        reason.as_str(),
        i32::try_from(correct).unwrap_or(i32::MAX),
        i32::from(pct),
    )
    .await?;
    audit::insert(
        &mut **tx,
        &audit::AuditEntry {
            actor_id: None,
            action: "attempt.submitted",
            entity: "attempt",
            entity_id: Some(attempt_id.to_string()),
            payload: json!({ "reason": reason.as_str(), "score": pct, "correct": correct, "total": total }),
        },
    )
    .await?;
    Ok(FinalizeOutcome::Finalized {
        score: pct,
        correct,
        total,
    })
}

/// How many running attempts a close finalizes inside its own transaction
/// (`docs/TRD.md` 6.7); the rest goes to [`finalize_closed_rooms`].
pub const CLOSE_INLINE_BATCH: i64 = 500;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CloseOutcome {
    /// Finalized with `room_closed` in this transaction.
    pub finalized: u64,
    /// Still open when the room became `closed`; a background job (or the
    /// sweeper tick) finishes them, and any student request on them is
    /// answered `ATTEMPT_SUBMITTED` meanwhile (`services::exam`).
    pub pending: u64,
}

/// Closes an active room: the room becomes `closed` and up to
/// [`CLOSE_INLINE_BATCH`] running attempts are finalized with `room_closed`
/// in the same transaction. A room that is not active is left untouched.
pub async fn close_room(
    tx: &mut PgTransaction<'_>,
    room_id: Uuid,
    actor_id: Option<Uuid>,
    cause: &str,
    now: OffsetDateTime,
) -> Result<CloseOutcome, ApiError> {
    close_room_with_limit(tx, room_id, actor_id, cause, now, CLOSE_INLINE_BATCH).await
}

/// [`close_room`] with an explicit inline batch size (tests use a small one).
pub async fn close_room_with_limit(
    tx: &mut PgTransaction<'_>,
    room_id: Uuid,
    actor_id: Option<Uuid>,
    cause: &str,
    now: OffsetDateTime,
    inline_limit: i64,
) -> Result<CloseOutcome, ApiError> {
    let Some(status) = rooms::lock_status(tx, room_id).await? else {
        return Err(ApiError::with_message(
            boemi_domain::ErrorCode::NotFound,
            "Room tidak ditemukan",
        ));
    };
    if status != "active" {
        return Ok(CloseOutcome::default());
    }
    // Closed first (6.7): once this commits, every student request on a
    // still-open attempt of this room is answered `ATTEMPT_SUBMITTED`.
    rooms::close(&mut **tx, room_id, now).await?;
    let mut finalized = 0;
    for attempt_id in attempts::open_ids_for_room(&mut **tx, room_id, inline_limit).await? {
        if let FinalizeOutcome::Finalized { .. } =
            finalize_attempt(tx, attempt_id, SubmitReason::RoomClosed, now).await?
        {
            finalized += 1;
        }
    }
    let pending =
        u64::try_from(attempts::count_open_for_room(&mut **tx, room_id).await?).unwrap_or(0);
    audit::insert(
        &mut **tx,
        &audit::AuditEntry {
            actor_id,
            action: "room.closed",
            entity: "room",
            entity_id: Some(room_id.to_string()),
            payload: json!({ "cause": cause, "attempts_finalized": finalized, "attempts_pending": pending }),
        },
    )
    .await?;
    Ok(CloseOutcome { finalized, pending })
}

/// Finalizes every open attempt that sits in a `closed` room with
/// `room_closed`, in batches of [`SWEEP_BATCH`] under `SKIP LOCKED`: the
/// background half of a big close (6.7) and the recovery path after a crash
/// mid-close. Runs from the heavy-job slot after a close and on every sweeper
/// tick. Returns how many attempts were finalized.
pub async fn finalize_closed_rooms(pool: &PgPool, now: OffsetDateTime) -> Result<u64, ApiError> {
    let mut finalized = 0;
    loop {
        let mut tx = pool.begin().await?;
        let batch = attempts::open_in_closed_rooms(&mut tx, SWEEP_BATCH).await?;
        let batch_len = batch.len();
        for attempt_id in batch {
            if let FinalizeOutcome::Finalized { .. } =
                finalize_attempt(&mut tx, attempt_id, SubmitReason::RoomClosed, now).await?
            {
                finalized += 1;
            }
        }
        tx.commit().await?;
        if batch_len < SWEEP_BATCH as usize {
            break;
        }
    }
    Ok(finalized)
}

/// Runs [`finalize_closed_rooms`] in the background under the shared
/// heavy-job slot (`docs/TRD.md` 8: one heavy job at a time) right after a
/// close that left attempts pending. The sweeper tick repeats the same job,
/// so nothing is lost if this task never runs.
pub fn spawn_finalize_closed_rooms(state: &AppState) {
    let pool = state.pool.clone();
    let slot = state.job_slot.clone();
    tokio::spawn(async move {
        let _permit = slot.acquire().await;
        match finalize_closed_rooms(&pool, OffsetDateTime::now_utc()).await {
            Ok(n) => tracing::info!(finalized = n, "closed-room remainder finalized"),
            Err(e) => tracing::warn!(error = %e.message, "closed-room remainder job failed"),
        }
    });
}

/// Batch size of one sweeper transaction (`docs/TRD.md` 6.6).
pub const SWEEP_BATCH: i64 = 500;

/// How far behind the sweeper is allowed to be before it is logged as an
/// alert (`docs/TRD.md` 8: "keterlambatan auto-submit > 30 detik").
pub const SWEEP_LATENESS_ALERT: time::Duration = time::Duration::seconds(30);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SweepReport {
    pub finalized: u64,
    /// `now - deadline_at` of the most overdue attempt finalized, if any.
    pub max_lateness: Option<time::Duration>,
    /// `(room_id, student_id)` of every attempt this sweep ended, for the
    /// monitor events sent after the commit (S13, 6.11).
    pub ended: Vec<(Uuid, Uuid)>,
}

/// The sweeper (`docs/TRD.md` 6.6, S6): finalizes every open attempt whose
/// `deadline_at` passed more than `grace_seconds` ago with `time_up`, in
/// batches of [`SWEEP_BATCH`] under `FOR UPDATE SKIP LOCKED`. The grace keeps
/// a late autosave inside `AUTOSAVE_GRACE_SECONDS` (6.3) from losing to the
/// sweeper. Safe to run from several instances at once.
pub async fn sweep_due(
    pool: &PgPool,
    now: OffsetDateTime,
    grace_seconds: u64,
) -> Result<SweepReport, ApiError> {
    let grace = time::Duration::seconds(i64::try_from(grace_seconds).unwrap_or(i64::MAX));
    let before = now - grace;
    let mut report = SweepReport::default();
    loop {
        let mut tx = pool.begin().await?;
        let due = attempts::due_attempts(&mut tx, before, SWEEP_BATCH).await?;
        let batch_len = due.len();
        for a in due {
            // The row is already locked by `due_attempts`; `finalize_attempt`
            // re-locks it (no-op inside the same transaction) and stays
            // idempotent.
            if let FinalizeOutcome::Finalized { .. } =
                finalize_attempt(&mut tx, a.id, SubmitReason::TimeUp, now).await?
            {
                let lateness = now - a.deadline_at;
                report.finalized += 1;
                report.ended.push((a.room_id, a.student_id));
                report.max_lateness =
                    Some(report.max_lateness.map_or(lateness, |m| m.max(lateness)));
                if lateness > SWEEP_LATENESS_ALERT {
                    tracing::warn!(attempt_id = %a.id, lateness_secs = lateness.whole_seconds(), "auto-submit terlambat");
                }
            }
        }
        tx.commit().await?;
        if batch_len < SWEEP_BATCH as usize {
            break;
        }
    }
    Ok(report)
}

/// [`sweep_due`] followed by one `participant` event per ended attempt, sent
/// only after each batch committed (S13, `docs/TRD.md` 6.11). This is what
/// the worker closure in `main.rs` runs.
pub async fn sweep_due_and_publish(
    state: &AppState,
    now: OffsetDateTime,
    grace_seconds: u64,
) -> Result<SweepReport, ApiError> {
    let report = sweep_due(&state.pool, now, grace_seconds).await?;
    for (room_id, student_id) in &report.ended {
        super::monitor::publish_participant(
            state,
            *room_id,
            *student_id,
            boemi_domain::monitor::MonitorEventCause::Submitted,
        )
        .await;
    }
    Ok(report)
}

// ---------- S15: amnesty (ADR-19, `docs/TRD.md` 6.13) ----------

/// `POST /teacher/rooms/{id}/attempts/{attempt_id}/amnesty` (FR-71, FR-72).
///
/// One transaction, lock order room (`FOR SHARE`) → attempt (`FOR UPDATE`),
/// the same order as [`close_room`], so a close and an amnesty never pass
/// each other: either the room is already closed and the amnesty is refused,
/// or the reopened attempt is finalized again by the close.
///
/// The active count goes back to 0 (`violations_forgiven = violation_count`);
/// the total, the `focus_violations` rows and `deadline_at` are untouched.
/// An attempt that a focus violation had submitted is reopened: the score is
/// cleared and computed again by [`finalize_attempt`] on the next submit.
pub async fn grant_amnesty(
    state: &AppState,
    teacher_id: Uuid,
    room_id: Uuid,
    attempt_id: Uuid,
) -> Result<AmnestyResponse, ApiError> {
    let now = OffsetDateTime::now_utc();
    let mut tx = state.pool.begin().await?;
    let Some(room) = rooms::share_lock(&mut tx, room_id).await? else {
        return Err(ApiError::with_message(
            ErrorCode::NotFound,
            super::rooms::ROOM_NOT_FOUND_MESSAGE,
        ));
    };
    if room.teacher_id != teacher_id {
        return Err(ApiError::new(ErrorCode::Forbidden));
    }
    let attempt = attempts::lock_for_amnesty(&mut tx, attempt_id)
        .await?
        .filter(|a| a.room_id == room_id)
        .ok_or_else(|| ApiError::with_message(ErrorCode::NotFound, "Attempt tidak ditemukan"))?;

    let active = active_violations(attempt.violation_count, attempt.violations_forgiven);
    let kind = amnesty_eligibility(&AmnestyFacts {
        room_active: room.status == "active",
        submitted: attempt.submitted_at.is_some(),
        submitted_by_focus_violation: attempt.submit_reason.as_deref()
            == Some(SubmitReason::FocusViolation.as_str()),
        active_violations: active,
        before_deadline: now < attempt.deadline_at,
    })
    .map_err(|refusal| {
        tracing::debug!(%attempt_id, ?refusal, "amnesty refused");
        ApiError::new(ErrorCode::AmnestyNotAllowed)
    })?;

    let amnesty_count = attempts::forgive_violations(&mut *tx, attempt.id).await?;
    let outcome = match kind {
        AmnestyKind::Reset => AmnestyOutcome::Reset,
        AmnestyKind::Reopen => {
            attempts::reopen(&mut *tx, attempt.id, Uuid::now_v7()).await?;
            AmnestyOutcome::Reopened
        }
    };
    audit::insert(
        &mut *tx,
        &audit::AuditEntry {
            actor_id: Some(teacher_id),
            action: "attempt.amnesty",
            entity: "attempt",
            entity_id: Some(attempt.id.to_string()),
            payload: json!({
                "room_id": room_id,
                "room_code": room.code,
                "student_id": attempt.student_id,
                "outcome": match outcome {
                    AmnestyOutcome::Reset => "reset",
                    AmnestyOutcome::Reopened => "reopened",
                },
                "forgiven": active,
                "violation_count": attempt.violation_count,
                "amnesty_count": amnesty_count,
                "max_focus_violations": room.max_focus_violations,
                "previous_submitted_at": attempt.submitted_at.map(|t| t.to_string()),
                "previous_score": attempt.score,
                "previous_correct_count": attempt.correct_count,
            }),
        },
    )
    .await?;
    tx.commit().await?;
    super::monitor::publish_participant(
        state,
        room_id,
        attempt.student_id,
        MonitorEventCause::Amnesty,
    )
    .await;
    Ok(AmnestyResponse {
        attempt_id: attempt.id,
        student_id: attempt.student_id,
        outcome,
        active_violation_count: 0,
        violation_count: u32::try_from(attempt.violation_count).unwrap_or(0),
        amnesty_count: u32::try_from(amnesty_count).unwrap_or(0),
        deadline_at: attempt.deadline_at,
        server_now: now,
    })
}
