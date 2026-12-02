//! Teacher progress, results and the `.xlsx` export (S8; FR-32–FR-35,
//! FR-39–FR-40). Pure helpers: participant status, score statistics, the
//! export layout and filename.

use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime, PrimitiveDateTime, UtcOffset, macros::format_description};
use utoipa::ToSchema;

use crate::grading::SubmitReason;

/// Status of one participant of a room (`docs/TRD.md` 13.2 `StatusBadge`):
/// Belum mulai / Sedang mengerjakan / Sudah mengirim. On a closed room
/// `not_started` is shown as "Tidak mengerjakan".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ParticipantStatus {
    NotStarted,
    InProgress,
    Submitted,
}

impl ParticipantStatus {
    pub fn of(started: bool, submitted: bool) -> Self {
        match (started, submitted) {
            (_, true) => Self::Submitted,
            (true, false) => Self::InProgress,
            (false, false) => Self::NotStarted,
        }
    }
}

/// Seconds left until `deadline` by the server clock, never negative.
pub fn remaining_seconds(now: OffsetDateTime, deadline: OffsetDateTime) -> i64 {
    (deadline - now).whole_seconds().max(0)
}

/// Summary of submitted scores (FR-32). `average` is rounded to one decimal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScoreStats {
    pub count: u32,
    pub average: Option<f64>,
    pub highest: Option<i32>,
    pub lowest: Option<i32>,
}

pub fn score_stats(scores: impl IntoIterator<Item = i32>) -> ScoreStats {
    let mut count = 0u32;
    let mut sum = 0i64;
    let mut highest: Option<i32> = None;
    let mut lowest: Option<i32> = None;
    for s in scores {
        count += 1;
        sum += i64::from(s);
        highest = Some(highest.map_or(s, |h| h.max(s)));
        lowest = Some(lowest.map_or(s, |l| l.min(s)));
    }
    let average = (count > 0).then(|| round1(sum as f64 / f64::from(count)));
    ScoreStats {
        count,
        average,
        highest,
        lowest,
    }
}

/// Rounds to one decimal (78.45 → 78.5).
pub fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// "Cara Submit" as the teacher reads it (export column, results table).
pub const fn submit_reason_label(reason: SubmitReason) -> &'static str {
    match reason {
        SubmitReason::Manual => "Dikirim siswa",
        SubmitReason::TimeUp => "Waktu habis",
        SubmitReason::FocusViolation => "Pelanggaran mode fokus",
        SubmitReason::RoomClosed => "Room ditutup",
    }
}

pub const NOT_TAKEN_LABEL: &str = "Tidak mengerjakan";
pub const IN_PROGRESS_LABEL: &str = "Sedang mengerjakan";

/// Layout of the results export (FR-35): one `.xlsx` sheet whose cells are
/// typed (text, number, date-time), so Excel, WPS and LibreOffice open it the
/// same way without an import dialog.
pub mod export {
    pub const SHEET_NAME: &str = "Nilai";

    /// The FR-35 columns plus "Amnesti" (FR-73, S15), in order.
    pub const HEADER: [&str; 11] = [
        "Nama",
        "NISN",
        "Kelas",
        "Nilai",
        "Jumlah Benar",
        "Jumlah Soal",
        "Waktu Mulai",
        "Waktu Submit",
        "Cara Submit",
        "Jumlah Pelanggaran",
        "Amnesti",
    ];

    /// Column widths in characters, same order as [`HEADER`].
    pub const COLUMN_WIDTHS: [f64; 11] = [
        32.0, 14.0, 14.0, 8.0, 14.0, 13.0, 20.0, 20.0, 24.0, 20.0, 10.0,
    ];

    /// Number format of the two time columns.
    pub const TIME_FORMAT: &str = "yyyy-mm-dd hh:mm:ss";
}

/// Wall-clock time in the school's offset (`REPORT_UTC_OFFSET`), as written
/// to the time columns of the export.
pub fn local_time(at: OffsetDateTime, offset: UtcOffset) -> PrimitiveDateTime {
    let local = at.to_offset(offset);
    PrimitiveDateTime::new(local.date(), local.time())
}

/// Lowercase ASCII slug of a title, max 40 characters ("Ulangan Harian 1" →
/// "ulangan-harian-1"). Non-ASCII letters are dropped.
pub fn slug(title: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in title.chars() {
        if c.is_ascii_alphanumeric() {
            if out.len() >= 40 {
                break;
            }
            if dash && !out.is_empty() {
                out.push('-');
            }
            dash = false;
            out.push(c.to_ascii_lowercase());
        } else {
            dash = true;
        }
    }
    out.trim_end_matches('-').to_owned()
}

/// `nilai-AB7XY2-ulangan-harian-1-20261117.xlsx`; the date is the export day
/// in the school's offset.
pub fn export_filename(code: &str, title: &str, day: Date) -> String {
    let fmt = format_description!("[year][month][day]");
    let date = day.format(&fmt).unwrap_or_default();
    let slug = slug(title);
    if slug.is_empty() {
        format!("nilai-{code}-{date}.xlsx")
    } else {
        format!("nilai-{code}-{slug}-{date}.xlsx")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::{date, datetime, offset};

    #[test]
    fn participant_status_from_attempt_state() {
        assert_eq!(
            ParticipantStatus::of(false, false),
            ParticipantStatus::NotStarted
        );
        assert_eq!(
            ParticipantStatus::of(true, false),
            ParticipantStatus::InProgress
        );
        assert_eq!(
            ParticipantStatus::of(true, true),
            ParticipantStatus::Submitted
        );
    }

    #[test]
    fn remaining_seconds_never_negative() {
        let now = datetime!(2026-11-17 01:00:00 UTC);
        assert_eq!(
            remaining_seconds(now, datetime!(2026-11-17 01:10:30 UTC)),
            630
        );
        assert_eq!(
            remaining_seconds(now, datetime!(2026-11-17 00:59:00 UTC)),
            0
        );
    }

    #[test]
    fn score_stats_cover_empty_single_and_rounding() {
        let empty = score_stats([]);
        assert_eq!(empty.count, 0);
        assert_eq!(empty.average, None);
        assert_eq!(empty.highest, None);
        let one = score_stats([70]);
        assert_eq!(
            (one.average, one.highest, one.lowest),
            (Some(70.0), Some(70), Some(70))
        );
        let many = score_stats([100, 67, 33]);
        assert_eq!(many.average, Some(66.7));
        assert_eq!((many.highest, many.lowest), (Some(100), Some(33)));
    }

    #[test]
    fn export_layout_has_ten_columns() {
        assert_eq!(export::HEADER.len(), export::COLUMN_WIDTHS.len());
        assert_eq!(export::HEADER[1], "NISN");
    }

    #[test]
    fn local_time_uses_school_offset() {
        assert_eq!(
            local_time(datetime!(2026-11-17 20:30:05 UTC), offset!(+7)),
            datetime!(2026-11-18 03:30:05)
        );
    }

    #[test]
    fn filename_is_ascii_and_dated() {
        assert_eq!(
            export_filename(
                "AB7XY2",
                "Ulangan Harian 1: Pecahan & Desimal",
                date!(2026 - 11 - 17)
            ),
            "nilai-AB7XY2-ulangan-harian-1-pecahan-desimal-20261117.xlsx"
        );
        assert_eq!(
            export_filename("AB7XY2", "Ujian ïïï", date!(2026 - 01 - 02)),
            "nilai-AB7XY2-ujian-20260102.xlsx"
        );
        assert_eq!(
            export_filename("AB7XY2", "!!!", date!(2026 - 01 - 02)),
            "nilai-AB7XY2-20260102.xlsx"
        );
        assert!(slug(&"a".repeat(100)).len() <= 40);
    }

    #[test]
    fn teacher_labels() {
        assert_eq!(
            submit_reason_label(SubmitReason::RoomClosed),
            "Room ditutup"
        );
    }
}
