//! Student history (FR-31, FR-36–FR-38; `docs/TRD.md` 5, 7). Rules:
//! - only this student's attempts are ever read (`attempts.student_id = user.id`);
//! - a score is serialized only through `HistoryScored`, built for `closed`
//!   rooms (FR-30); open rooms map to `HistoryWaiting`, a struct with no
//!   score field at all;
//! - "Tidak mengerjakan" is a `closed` room targeting the student's current
//!   class without an attempt (ADR-06: target classes drive this status, not
//!   access);
//! - an open attempt in a room that is already `closed` (remainder of a big
//!   close, 6.7) is finalized with `room_closed` before it is reported.

use boemi_domain::{
    ErrorCode,
    exam::{HistoryStatus, history_status},
    grading::SubmitReason,
    rooms::RoomStatus,
};
use boemi_infra::repos::attempts::{self, HistoryRow};
use time::OffsetDateTime;
use uuid::Uuid;

use super::attempts::finalize_attempt;
use crate::{
    auth::AuthUser,
    error::ApiError,
    routes::{
        student::{
            HistoryResult, HistoryScored, HistoryWaiting, StudentHistoryDetail, StudentHistoryItem,
            StudentHistoryResponse,
        },
        teacher::RoomSubject,
    },
    state::AppState,
};

fn count_u32(n: i32) -> u32 {
    u32::try_from(n).unwrap_or(0)
}

/// Rows of this student's history, after ending any attempt left open in a
/// `closed` room (6.7) so every closed room reports a score.
async fn rows(
    state: &AppState,
    user: &AuthUser,
    room_id: Option<Uuid>,
) -> Result<Vec<HistoryRow>, ApiError> {
    let mut rows = attempts::history_rows(&state.pool, user.id, user.class_id, room_id).await?;
    let stale: Vec<Uuid> = rows
        .iter()
        .filter(|r| r.room_status == "closed" && r.attempt_id.is_some() && r.submitted_at.is_none())
        .filter_map(|r| r.attempt_id)
        .collect();
    if !stale.is_empty() {
        let now = OffsetDateTime::now_utc();
        let mut tx = state.pool.begin().await?;
        for id in stale {
            finalize_attempt(&mut tx, id, SubmitReason::RoomClosed, now).await?;
        }
        tx.commit().await?;
        rows = attempts::history_rows(&state.pool, user.id, user.class_id, room_id).await?;
    }
    Ok(rows)
}

/// Maps one row to its result variant; `None` when the room does not belong
/// in the history (cannot happen for rows the query returns, kept as a guard).
fn result_of(row: &HistoryRow) -> Option<(HistoryStatus, HistoryResult)> {
    let room_status: RoomStatus = row.room_status.parse().ok()?;
    let status = history_status(room_status, row.attempt_id.is_some(), row.in_target_class)?;
    let result = match status {
        HistoryStatus::NotTaken => HistoryResult::NotTaken,
        HistoryStatus::WaitingResult => HistoryResult::WaitingResult(HistoryWaiting {
            started_at: row.started_at?,
            submitted_at: row.submitted_at,
            in_progress: row.submitted_at.is_none(),
        }),
        HistoryStatus::ScoreAvailable => HistoryResult::ScoreAvailable(HistoryScored {
            score: u8::try_from(row.score?).unwrap_or(0),
            correct_count: count_u32(row.correct_count?),
            total_questions: count_u32(row.total_questions?),
            started_at: row.started_at?,
            submitted_at: row.submitted_at?,
            submit_reason: row.submit_reason.as_deref()?.parse().ok()?,
        }),
    };
    Some((status, result))
}

fn subject_of(row: &HistoryRow) -> RoomSubject {
    RoomSubject {
        id: row.subject_id,
        name: row.subject_name.clone(),
    }
}

/// `GET /student/history?status=` (FR-31, FR-36, FR-37).
pub async fn list(
    state: &AppState,
    user: &AuthUser,
    filter: Option<HistoryStatus>,
) -> Result<StudentHistoryResponse, ApiError> {
    let now = OffsetDateTime::now_utc();
    let items = rows(state, user, None)
        .await?
        .iter()
        .filter_map(|row| {
            let (status, result) = result_of(row)?;
            if filter.is_some_and(|f| f != status) {
                return None;
            }
            Some(StudentHistoryItem {
                room_id: row.room_id,
                code: row.code.clone(),
                title: row.title.clone(),
                subject: subject_of(row),
                teacher_name: row.teacher_name.clone(),
                closed_at: row.closed_at,
                result,
            })
        })
        .collect();
    Ok(StudentHistoryResponse {
        items,
        server_now: now,
    })
}

/// `GET /student/history/{room_id}` (FR-38): `404` unless the room is part
/// of this student's history, so another student's attempt is never read.
pub async fn detail(
    state: &AppState,
    user: &AuthUser,
    room_id: Uuid,
) -> Result<StudentHistoryDetail, ApiError> {
    let now = OffsetDateTime::now_utc();
    let rows = rows(state, user, Some(room_id)).await?;
    let (row, result) = rows
        .iter()
        .find_map(|row| result_of(row).map(|(_, result)| (row, result)))
        .ok_or_else(|| {
            ApiError::with_message(ErrorCode::NotFound, "Riwayat ujian tidak ditemukan")
        })?;
    Ok(StudentHistoryDetail {
        room_id: row.room_id,
        code: row.code.clone(),
        title: row.title.clone(),
        subject: subject_of(row),
        teacher_name: row.teacher_name.clone(),
        question_count: count_u32(row.question_count),
        duration_minutes: count_u32(row.duration_minutes),
        closed_at: row.closed_at,
        result,
        server_now: now,
    })
}
