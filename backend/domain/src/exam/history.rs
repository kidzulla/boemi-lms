//! Student history status (FR-31, FR-36–FR-38; `docs/TRD.md` 13.2): one of
//! three states per room, decided from the room status and whether this
//! student has an attempt. Scores are only ever released for `closed` rooms
//! (FR-30), and a room without an attempt only counts as "Tidak mengerjakan"
//! once it is closed and targets the student's class (ADR-06: target classes
//! never gate access, they only drive this status).

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::rooms::RoomStatus;

/// Status baris riwayat (`StatusBadge`: Menunggu hasil / Nilai tersedia /
/// Tidak mengerjakan). Also the `?status=` filter value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum HistoryStatus {
    /// Attempt ada (berjalan atau terkirim) tetapi room belum Ditutup.
    WaitingResult,
    /// Room Ditutup dan siswa punya attempt: nilai boleh ditampilkan.
    ScoreAvailable,
    /// Room Ditutup untuk kelas siswa, tanpa attempt.
    NotTaken,
}

impl HistoryStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::WaitingResult => "waiting_result",
            Self::ScoreAvailable => "score_available",
            Self::NotTaken => "not_taken",
        }
    }
}

impl fmt::Display for HistoryStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("status riwayat tidak dikenal: {0}")]
pub struct UnknownHistoryStatus(pub String);

impl FromStr for HistoryStatus {
    type Err = UnknownHistoryStatus;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "waiting_result" => Ok(Self::WaitingResult),
            "score_available" => Ok(Self::ScoreAvailable),
            "not_taken" => Ok(Self::NotTaken),
            other => Err(UnknownHistoryStatus(other.to_owned())),
        }
    }
}

/// The one rule behind every history row. `None` means the room does not
/// belong in this student's history at all (no attempt and the room is not
/// a closed room of their class).
pub fn history_status(
    room_status: RoomStatus,
    has_attempt: bool,
    in_target_class: bool,
) -> Option<HistoryStatus> {
    match (room_status, has_attempt) {
        (RoomStatus::Closed, true) => Some(HistoryStatus::ScoreAvailable),
        (_, true) => Some(HistoryStatus::WaitingResult),
        (RoomStatus::Closed, false) if in_target_class => Some(HistoryStatus::NotTaken),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_room_with_attempt_releases_the_score() {
        assert_eq!(
            history_status(RoomStatus::Closed, true, true),
            Some(HistoryStatus::ScoreAvailable)
        );
        // Outside the target class but took it anyway (ADR-06): still scored.
        assert_eq!(
            history_status(RoomStatus::Closed, true, false),
            Some(HistoryStatus::ScoreAvailable)
        );
    }

    #[test]
    fn open_room_with_attempt_waits_for_the_result() {
        for status in [RoomStatus::Active, RoomStatus::Draft] {
            assert_eq!(
                history_status(status, true, true),
                Some(HistoryStatus::WaitingResult)
            );
            assert_eq!(
                history_status(status, true, false),
                Some(HistoryStatus::WaitingResult)
            );
        }
    }

    #[test]
    fn not_taken_only_for_closed_rooms_of_the_students_class() {
        assert_eq!(
            history_status(RoomStatus::Closed, false, true),
            Some(HistoryStatus::NotTaken)
        );
        assert_eq!(history_status(RoomStatus::Closed, false, false), None);
        assert_eq!(history_status(RoomStatus::Active, false, true), None);
        assert_eq!(history_status(RoomStatus::Draft, false, true), None);
    }

    #[test]
    fn status_round_trips() {
        for s in [
            HistoryStatus::WaitingResult,
            HistoryStatus::ScoreAvailable,
            HistoryStatus::NotTaken,
        ] {
            assert_eq!(s.as_str().parse::<HistoryStatus>().unwrap(), s);
        }
        assert!("all".parse::<HistoryStatus>().is_err());
    }
}
