//! Teacher progress, results and `.xlsx` export (S8; FR-32–FR-35, FR-40).
//! Ownership is checked here (`rooms.teacher_id = user.id`, CLAUDE.md):
//! another teacher's room → `403 FORBIDDEN`, missing → `404 NOT_FOUND`.
//! Scores are served to the owning teacher while the room is Aktif or
//! Ditutup (FR-34); students still only see them after `closed` (FR-30).

use axum::{
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use boemi_domain::{
    ErrorCode,
    exam::{AmnestyFacts, active_violations, amnesty_eligibility},
    grading::SubmitReason,
    reports::{
        IN_PROGRESS_LABEL, NOT_TAKEN_LABEL, ParticipantStatus, export, export_filename, local_time,
        remaining_seconds, score_stats, submit_reason_label,
    },
    rooms::RoomStatus,
};
use boemi_infra::repos::{
    reports::{self, ParticipantRow},
    rooms::{self, RoomRow},
};
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook, XlsxError};
use serde_json::json;
use time::{OffsetDateTime, UtcOffset};
use uuid::Uuid;

use super::{admin::record, rooms::missing_or_forbidden};
use crate::{
    error::ApiError,
    routes::teacher::{
        RoomClass,
        reports::{
            ProgressCounts, ProgressRow, ResultRow, ResultsSummary, RoomProgressResponse,
            RoomResultsResponse,
        },
    },
    state::AppState,
};

pub const RESULTS_IN_DRAFT_MESSAGE: &str = "Rekap tersedia setelah room diaktifkan";
pub const EXPORT_BUSY_MESSAGE: &str = "Unduhan rekap lain sedang berjalan. Coba lagi sebentar.";
pub const XLSX_CONTENT_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
pub const NOT_STARTED_LABEL: &str = "Belum mulai";

async fn owned_room(state: &AppState, teacher_id: Uuid, id: Uuid) -> Result<RoomRow, ApiError> {
    match rooms::find_for_teacher(&state.pool, teacher_id, id).await? {
        Some(row) => Ok(row),
        None => Err(missing_or_forbidden(state, id).await),
    }
}

fn room_status(row: &RoomRow) -> RoomStatus {
    row.status.parse().unwrap_or(RoomStatus::Draft)
}

fn ensure_results_available(status: RoomStatus) -> Result<(), ApiError> {
    if status == RoomStatus::Draft {
        return Err(ApiError::with_message(
            ErrorCode::RoomLocked,
            RESULTS_IN_DRAFT_MESSAGE,
        ));
    }
    Ok(())
}

fn class_of(row: &ParticipantRow) -> Option<RoomClass> {
    Some(RoomClass {
        id: row.class_id?,
        name: row.class_name.clone()?,
        academic_year: row.academic_year.clone().unwrap_or_default(),
    })
}

fn status_of(row: &ParticipantRow) -> ParticipantStatus {
    ParticipantStatus::of(row.started_at.is_some(), row.submitted_at.is_some())
}

fn reason_of(row: &ParticipantRow) -> Option<SubmitReason> {
    row.submit_reason.as_deref().and_then(|r| r.parse().ok())
}

fn active_of(row: &ParticipantRow) -> u32 {
    active_violations(row.violation_count, row.violations_forgiven)
}

fn amnesties_of(row: &ParticipantRow) -> u32 {
    u32::try_from(row.amnesty_count).unwrap_or(0)
}

/// Whether the Amnesti button may show for this row: the same pure rule the
/// endpoint enforces under the row locks (`docs/TRD.md` 6.13).
fn can_amnesty(row: &ParticipantRow, room_status: RoomStatus, now: OffsetDateTime) -> bool {
    row.attempt_id.is_some()
        && amnesty_eligibility(&AmnestyFacts {
            room_active: room_status == RoomStatus::Active,
            submitted: row.submitted_at.is_some(),
            submitted_by_focus_violation: reason_of(row) == Some(SubmitReason::FocusViolation),
            active_violations: active_of(row),
            before_deadline: row.deadline_at.is_some_and(|d| now < d),
        })
        .is_ok()
}

pub async fn progress(
    state: &AppState,
    teacher_id: Uuid,
    id: Uuid,
) -> Result<RoomProgressResponse, ApiError> {
    let room = owned_room(state, teacher_id, id).await?;
    let rows = reports::participants(&state.pool, id).await?;
    let now = OffsetDateTime::now_utc();
    let status_now = room_status(&room);
    let mut counts = ProgressCounts {
        participants: 0,
        not_started: 0,
        in_progress: 0,
        submitted: 0,
    };
    let items = rows
        .into_iter()
        .map(|row| {
            let status = status_of(&row);
            counts.participants += 1;
            match status {
                ParticipantStatus::NotStarted => counts.not_started += 1,
                ParticipantStatus::InProgress => counts.in_progress += 1,
                ParticipantStatus::Submitted => counts.submitted += 1,
            }
            ProgressRow {
                student_id: row.student_id,
                class: class_of(&row),
                in_target_class: row.in_target_class,
                status,
                remaining_seconds: match (status, row.deadline_at) {
                    (ParticipantStatus::InProgress, Some(d)) => Some(remaining_seconds(now, d)),
                    _ => None,
                },
                submit_reason: reason_of(&row),
                started_at: row.started_at,
                deadline_at: row.deadline_at,
                submitted_at: row.submitted_at,
                violation_count: row.violation_count,
                page_closed_count: row.page_closed_count,
                attempt_id: row.attempt_id,
                active_violation_count: active_of(&row),
                amnesty_count: amnesties_of(&row),
                can_amnesty: can_amnesty(&row, status_now, now),
                full_name: row.full_name,
                nisn: row.nisn,
            }
        })
        .collect();
    Ok(RoomProgressResponse {
        room_id: id,
        room_status: status_now,
        server_now: now,
        max_focus_violations: super::rooms::focus_limit(room.max_focus_violations),
        counts,
        items,
    })
}

pub async fn results(
    state: &AppState,
    teacher_id: Uuid,
    id: Uuid,
) -> Result<RoomResultsResponse, ApiError> {
    let room = owned_room(state, teacher_id, id).await?;
    let status = room_status(&room);
    ensure_results_available(status)?;
    let rows = reports::participants(&state.pool, id).await?;
    let stats = score_stats(
        rows.iter()
            .filter(|r| r.submitted_at.is_some())
            .filter_map(|r| r.score),
    );
    let submitted = rows.iter().filter(|r| r.submitted_at.is_some()).count();
    let summary = ResultsSummary {
        participants: i64::try_from(rows.len()).unwrap_or(i64::MAX),
        submitted: i64::try_from(submitted).unwrap_or(i64::MAX),
        average_score: stats.average,
        highest_score: stats.highest,
        lowest_score: stats.lowest,
    };
    let items = rows
        .into_iter()
        .map(|row| {
            let status = status_of(&row);
            let done = status == ParticipantStatus::Submitted;
            ResultRow {
                student_id: row.student_id,
                class: class_of(&row),
                in_target_class: row.in_target_class,
                status,
                score: row.score.filter(|_| done),
                correct_count: row.correct_count.filter(|_| done),
                total_questions: row.total_questions,
                started_at: row.started_at,
                submitted_at: row.submitted_at,
                submit_reason: reason_of(&row),
                violation_count: row.violation_count,
                page_closed_count: row.page_closed_count,
                active_violation_count: active_of(&row),
                amnesty_count: amnesties_of(&row),
                full_name: row.full_name,
                nisn: row.nisn,
            }
        })
        .collect();
    Ok(RoomResultsResponse {
        room_id: id,
        room_status: status,
        question_count: u32::try_from(room.question_count).unwrap_or(0),
        max_focus_violations: super::rooms::focus_limit(room.max_focus_violations),
        summary,
        items,
    })
}

/// "Cara Submit" of a participant (FR-35): how the attempt was sent, or where
/// the student stands when there is nothing sent yet.
fn how_submitted(row: &ParticipantRow, room_status: RoomStatus) -> &'static str {
    match status_of(row) {
        ParticipantStatus::Submitted => reason_of(row).map_or("", submit_reason_label),
        ParticipantStatus::InProgress => IN_PROGRESS_LABEL,
        ParticipantStatus::NotStarted if room_status == RoomStatus::Closed => NOT_TAKEN_LABEL,
        ParticipantStatus::NotStarted => NOT_STARTED_LABEL,
    }
}

fn excel_time(at: OffsetDateTime, offset: UtcOffset) -> Result<ExcelDateTime, XlsxError> {
    let local = local_time(at, offset);
    ExcelDateTime::from_ymd(
        u16::try_from(local.year()).unwrap_or(1900),
        u8::from(local.month()),
        local.day(),
    )?
    .and_hms(
        u16::from(local.hour()),
        local.minute(),
        f64::from(local.second()),
    )
}

/// Builds the results workbook (FR-35): one sheet, a bold frozen header with
/// a filter, then one row per participant. Every cell is typed: names, NISN
/// and class are **strings** (so a name such as `=HYPERLINK(...)` is never a
/// formula and a NISN keeps its leading zeros, `docs/TRD.md` 7), scores and
/// counts are numbers, times are date-times in the school's offset.
pub fn results_workbook(
    rows: &[ParticipantRow],
    room_status: RoomStatus,
    room_question_count: i32,
    offset: UtcOffset,
) -> Result<Vec<u8>, XlsxError> {
    const NISN_COL: u16 = 1;
    let bold = Format::new().set_bold();
    let text = Format::new().set_num_format("@");
    let time = Format::new().set_num_format(export::TIME_FORMAT);

    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.set_name(export::SHEET_NAME)?;
    for (col, (title, width)) in (0u16..).zip(export::HEADER.iter().zip(export::COLUMN_WIDTHS)) {
        sheet.write_string_with_format(0, col, *title, &bold)?;
        sheet.set_column_width(col, width)?;
    }
    // NISN stays text even when the teacher retypes a cell.
    sheet.set_column_format(NISN_COL, &text)?;
    sheet.set_freeze_panes(1, 0)?;

    for (line, row) in (1u32..).zip(rows) {
        let done = status_of(row) == ParticipantStatus::Submitted;
        sheet.write_string(line, 0, &row.full_name)?;
        if let Some(nisn) = row.nisn.as_deref().filter(|n| !n.is_empty()) {
            sheet.write_string_with_format(line, NISN_COL, nisn, &text)?;
        }
        if let Some(class) = row.class_name.as_deref() {
            sheet.write_string(line, 2, class)?;
        }
        if let Some(score) = row.score.filter(|_| done) {
            sheet.write_number(line, 3, score)?;
        }
        if let Some(correct) = row.correct_count.filter(|_| done) {
            sheet.write_number(line, 4, correct)?;
        }
        sheet.write_number(line, 5, row.total_questions.unwrap_or(room_question_count))?;
        if let Some(at) = row.started_at {
            sheet.write_datetime_with_format(line, 6, &excel_time(at, offset)?, &time)?;
        }
        if let Some(at) = row.submitted_at {
            sheet.write_datetime_with_format(line, 7, &excel_time(at, offset)?, &time)?;
        }
        sheet.write_string(line, 8, how_submitted(row, room_status))?;
        // Total violations, never reset by an amnesty (FR-73).
        sheet.write_number(line, 9, row.violation_count)?;
        sheet.write_number(line, 10, row.amnesty_count)?;
    }
    let last_row = u32::try_from(rows.len()).unwrap_or(u32::MAX);
    let last_col = u16::try_from(export::HEADER.len() - 1).unwrap_or(0);
    sheet.autofilter(0, 0, last_row, last_col)?;
    workbook.save_to_buffer()
}

/// Serves the results as `.xlsx` (`docs/TRD.md` 8). A workbook is a zip
/// archive, so it is built in memory (a room has at most a few thousand
/// participants, well under 1 MB) on a blocking thread. At most one export
/// is built at a time; later requests wait up to `results_export_wait`.
pub async fn results_xlsx(
    state: &AppState,
    teacher_id: Uuid,
    id: Uuid,
) -> Result<Response, ApiError> {
    let room = owned_room(state, teacher_id, id).await?;
    let status = room_status(&room);
    ensure_results_available(status)?;
    let busy = || ApiError::with_message(ErrorCode::RateLimited, EXPORT_BUSY_MESSAGE);
    let permit = tokio::time::timeout(
        state.results_export_wait,
        state.results_export_slot.clone().acquire_owned(),
    )
    .await
    .map_err(|_| busy())?
    .map_err(|_| busy())?;

    let offset = state.config.report_utc_offset;
    let now = OffsetDateTime::now_utc();
    let filename = export_filename(&room.code, &room.title, now.to_offset(offset).date());
    let rows = reports::participants(&state.pool, id).await?;
    let written = rows.len();
    let question_count = room.question_count;
    let bytes = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        results_workbook(&rows, status, question_count, offset)
    })
    .await
    .map_err(|e| {
        tracing::error!(room_id = %id, error = %e, "results export task failed");
        ApiError::new(ErrorCode::InternalError)
    })?
    .map_err(|e| {
        tracing::error!(room_id = %id, error = %e, "results export failed");
        ApiError::new(ErrorCode::InternalError)
    })?;
    record(
        &state.pool,
        teacher_id,
        "room.results_exported",
        "room",
        id,
        json!({ "format": "xlsx", "filename": filename, "room_status": status.as_str() }),
    )
    .await?;
    tracing::info!(room_id = %id, written, bytes = bytes.len(), "results export finished");

    // The filename is ASCII by construction (`export_filename`).
    let disposition = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\""))
        .unwrap_or_else(|_| HeaderValue::from_static("attachment"));
    Ok((
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static(XLSX_CONTENT_TYPE),
            ),
            (header::CONTENT_DISPOSITION, disposition),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        bytes,
    )
        .into_response())
}
