//! Exam monitoring for proctors and teachers (S11, ADR-15, FR-55–FR-58,
//! FR-64). Pure rules: participant status as the monitor sees it, the
//! "Perlu ditegur" flag, which rooms a dashboard may still read, the row
//! order of `docs/TRD.md` 6.11, and parsing the `codes` query parameter.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};
use utoipa::ToSchema;

use crate::{grading::SubmitReason, rooms::RoomCode, rooms::RoomStatus};

/// A closed room stays readable (last data, no longer updated) for this long
/// after `closed_at` (FR-64); afterwards it is `unavailable`.
pub const CLOSED_VISIBLE_FOR: Duration = Duration::hours(24);

/// Status of one participant on the monitoring dashboard (FR-56).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MonitorStatus {
    /// Belum mulai (room Aktif).
    NotStarted,
    /// Sedang mengerjakan.
    InProgress,
    /// Sudah mengirim.
    Submitted,
    /// Tidak mengerjakan: never started and the room is closed.
    NotTaken,
}

impl MonitorStatus {
    /// `room_closed`: a closed room has no one "in progress" any more. An
    /// attempt still open there is only waiting for the close job (6.7) and
    /// is shown as sent with "Room ditutup" (FR-64).
    pub const fn of(started: bool, submitted: bool, room_closed: bool) -> Self {
        match (started, submitted, room_closed) {
            (_, true, _) | (true, false, true) => Self::Submitted,
            (true, false, false) => Self::InProgress,
            (false, false, true) => Self::NotTaken,
            (false, false, false) => Self::NotStarted,
        }
    }
}

/// "Perlu ditegur" (FR-58, FR-74): the student is still working and has at
/// least one focus violation that counts toward the room's limit.
pub const fn needs_attention(status: MonitorStatus, active_violations: u32) -> bool {
    matches!(status, MonitorStatus::InProgress) && active_violations >= 1
}

/// "Kesempatan terakhir" (FR-74): still working and one more counted
/// violation submits the answers. Only for rooms whose limit was raised
/// above the default: with a limit of 2, "Perlu ditegur" has always meant
/// exactly that, and rooms from before S15 keep their wording.
pub const fn last_chance(status: MonitorStatus, active_violations: u32, limit: u32) -> bool {
    matches!(status, MonitorStatus::InProgress)
        && limit > crate::exam::FOCUS_LIMIT_DEFAULT
        && crate::exam::is_last_chance(active_violations, limit)
}

/// Submit reason shown for a participant. An attempt still open in a closed
/// room is reported as `room_closed` (see [`MonitorStatus::of`]).
pub fn shown_submit_reason(
    status: MonitorStatus,
    stored: Option<SubmitReason>,
) -> Option<SubmitReason> {
    match status {
        MonitorStatus::Submitted => stored.or(Some(SubmitReason::RoomClosed)),
        _ => None,
    }
}

/// What a dashboard may read for one Room ID in its list (`docs/TRD.md` 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MonitorRoomStatus {
    Active,
    /// Closed ≤ 24 hours ago: last data, not updated (FR-64).
    Closed,
    /// Missing, Draf, closed long ago, or a malformed code. The client drops
    /// it and shows "Room tidak tersedia lagi".
    Unavailable,
}

impl MonitorRoomStatus {
    pub fn of(status: RoomStatus, closed_at: Option<OffsetDateTime>, now: OffsetDateTime) -> Self {
        match status {
            RoomStatus::Active => Self::Active,
            RoomStatus::Closed => match closed_at {
                Some(at) if now - at <= CLOSED_VISIBLE_FOR => Self::Closed,
                _ => Self::Unavailable,
            },
            RoomStatus::Draft => Self::Unavailable,
        }
    }

    pub const fn readable(self) -> bool {
        matches!(self, Self::Active | Self::Closed)
    }
}

/// Row order of the monitoring table (`docs/TRD.md` 6.11, FR-58, FR-74):
/// Kesempatan terakhir → Perlu ditegur → Sedang mengerjakan (least time left
/// first) → Belum mulai → Sudah mengirim → Tidak mengerjakan; ties by name.
pub const fn rank(status: MonitorStatus, needs_attention: bool, last_chance: bool) -> u8 {
    match status {
        MonitorStatus::InProgress if last_chance => 0,
        MonitorStatus::InProgress if needs_attention => 1,
        MonitorStatus::InProgress => 2,
        MonitorStatus::NotStarted => 3,
        MonitorStatus::Submitted => 4,
        MonitorStatus::NotTaken => 5,
    }
}

/// The fields [`compare`] needs from one row.
#[derive(Debug, Clone, Copy)]
pub struct SortKey<'a> {
    pub status: MonitorStatus,
    pub needs_attention: bool,
    pub last_chance: bool,
    pub deadline_at: Option<OffsetDateTime>,
    pub full_name: &'a str,
}

pub fn compare(a: &SortKey<'_>, b: &SortKey<'_>) -> Ordering {
    rank(a.status, a.needs_attention, a.last_chance)
        .cmp(&rank(b.status, b.needs_attention, b.last_chance))
        .then_with(|| match (a.status, b.status) {
            // Least time left first; a missing deadline sorts last.
            (MonitorStatus::InProgress, MonitorStatus::InProgress) => {
                match (a.deadline_at, b.deadline_at) {
                    (Some(x), Some(y)) => x.cmp(&y),
                    (Some(_), None) => Ordering::Less,
                    (None, Some(_)) => Ordering::Greater,
                    (None, None) => Ordering::Equal,
                }
            }
            _ => Ordering::Equal,
        })
        .then_with(|| a.full_name.to_lowercase().cmp(&b.full_name.to_lowercase()))
}

/// Why `?codes=` was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodesError {
    TooMany { max: usize },
}

/// One entry of `?codes=`: the normalized code, or the raw text (uppercased)
/// when it is not a valid Room ID; the latter is always `unavailable`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RequestedCode {
    Valid(RoomCode),
    Malformed(String),
}

impl RequestedCode {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Valid(code) => code.as_str(),
            Self::Malformed(raw) => raw,
        }
    }
}

/// Splits the comma-separated `codes` parameter, trims, uppercases, drops
/// empties and duplicates (first one wins), keeps the client's order, and
/// refuses more than `max` distinct codes.
pub fn parse_codes(raw: &str, max: usize) -> Result<Vec<RequestedCode>, CodesError> {
    let mut out: Vec<RequestedCode> = Vec::new();
    for part in raw.split(',') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        let code = match RoomCode::parse(trimmed) {
            Some(code) => RequestedCode::Valid(code),
            // Cap what is echoed back so a long junk value is not mirrored.
            None => RequestedCode::Malformed(
                trimmed.chars().take(16).collect::<String>().to_uppercase(),
            ),
        };
        if out.iter().any(|c| c.as_str() == code.as_str()) {
            continue;
        }
        out.push(code);
        if out.len() > max {
            return Err(CodesError::TooMany { max });
        }
    }
    Ok(out)
}

/// Why a `participant` event was sent on the live stream (S13, ADR-16,
/// `docs/TRD.md` 6.11 trigger table). Autosave never sends one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MonitorEventCause {
    /// Attempt created.
    Started,
    /// Attempt resumed (new device or reload).
    Resumed,
    /// A counted focus violation below the room's limit ("Perlu ditegur").
    Violation,
    /// Attempt ended: manual, time up, the violation that reached the
    /// room's limit, or room closed.
    Submitted,
    /// The teacher granted an amnesty (S15): the active count is 0 again,
    /// and an attempt a violation had submitted is running again.
    Amnesty,
    /// `page_closed` beacon: a note, not a violation.
    PageClosed,
}

impl MonitorEventCause {
    /// Cause after a counted violation: the one that reaches the room's
    /// limit submits (6.4, 6.13).
    pub const fn after_violation(submitted: bool) -> Self {
        if submitted {
            Self::Submitted
        } else {
            Self::Violation
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    #[test]
    fn status_on_active_room() {
        assert_eq!(
            MonitorStatus::of(false, false, false),
            MonitorStatus::NotStarted
        );
        assert_eq!(
            MonitorStatus::of(true, false, false),
            MonitorStatus::InProgress
        );
        assert_eq!(
            MonitorStatus::of(true, true, false),
            MonitorStatus::Submitted
        );
    }

    #[test]
    fn status_on_closed_room() {
        assert_eq!(
            MonitorStatus::of(false, false, true),
            MonitorStatus::NotTaken
        );
        assert_eq!(
            MonitorStatus::of(true, true, true),
            MonitorStatus::Submitted
        );
        // Still open only because the close job has not reached it yet.
        assert_eq!(
            MonitorStatus::of(true, false, true),
            MonitorStatus::Submitted
        );
    }

    #[test]
    fn needs_attention_while_working_with_active_violations() {
        assert!(needs_attention(MonitorStatus::InProgress, 1));
        assert!(needs_attention(MonitorStatus::InProgress, 3));
        // No violation yet, or an amnesty brought the count back to 0.
        assert!(!needs_attention(MonitorStatus::InProgress, 0));
        assert!(!needs_attention(MonitorStatus::Submitted, 1));
        assert!(!needs_attention(MonitorStatus::NotStarted, 1));
        assert!(!needs_attention(MonitorStatus::NotTaken, 1));
    }

    #[test]
    fn last_chance_is_one_below_the_room_limit_while_working() {
        // Default limit: stays "Perlu ditegur", as before S15.
        assert!(!last_chance(MonitorStatus::InProgress, 1, 2));
        assert!(last_chance(MonitorStatus::InProgress, 2, 3));
        assert!(last_chance(MonitorStatus::InProgress, 3, 4));
        assert!(!last_chance(MonitorStatus::InProgress, 2, 4));
        assert!(!last_chance(MonitorStatus::InProgress, 0, 2));
        assert!(!last_chance(MonitorStatus::Submitted, 3, 4));
    }

    #[test]
    fn submit_reason_for_open_attempt_in_closed_room() {
        assert_eq!(
            shown_submit_reason(MonitorStatus::Submitted, None),
            Some(SubmitReason::RoomClosed)
        );
        assert_eq!(
            shown_submit_reason(MonitorStatus::Submitted, Some(SubmitReason::Manual)),
            Some(SubmitReason::Manual)
        );
        assert_eq!(
            shown_submit_reason(MonitorStatus::InProgress, Some(SubmitReason::Manual)),
            None
        );
    }

    #[test]
    fn room_visibility() {
        let now = datetime!(2026-11-22 10:00 UTC);
        assert_eq!(
            MonitorRoomStatus::of(RoomStatus::Active, None, now),
            MonitorRoomStatus::Active
        );
        assert_eq!(
            MonitorRoomStatus::of(RoomStatus::Draft, None, now),
            MonitorRoomStatus::Unavailable
        );
        assert_eq!(
            MonitorRoomStatus::of(RoomStatus::Closed, Some(now - Duration::hours(24)), now),
            MonitorRoomStatus::Closed
        );
        assert_eq!(
            MonitorRoomStatus::of(
                RoomStatus::Closed,
                Some(now - Duration::hours(24) - Duration::seconds(1)),
                now
            ),
            MonitorRoomStatus::Unavailable
        );
        assert_eq!(
            MonitorRoomStatus::of(RoomStatus::Closed, None, now),
            MonitorRoomStatus::Unavailable
        );
        assert!(MonitorRoomStatus::Closed.readable());
        assert!(!MonitorRoomStatus::Unavailable.readable());
    }

    #[test]
    fn row_order_follows_trd_6_11() {
        let now = datetime!(2026-11-22 10:00 UTC);
        let rows = [
            ("Zaki", MonitorStatus::NotTaken, false, false, None),
            ("Yuni", MonitorStatus::Submitted, false, false, None),
            ("Wati", MonitorStatus::NotStarted, false, false, None),
            (
                "Budi",
                MonitorStatus::InProgress,
                false,
                false,
                Some(now + Duration::minutes(20)),
            ),
            (
                "Citra",
                MonitorStatus::InProgress,
                false,
                false,
                Some(now + Duration::minutes(5)),
            ),
            (
                "Dodi",
                MonitorStatus::InProgress,
                true,
                false,
                Some(now + Duration::minutes(30)),
            ),
            (
                "Eka",
                MonitorStatus::InProgress,
                true,
                true,
                Some(now + Duration::minutes(40)),
            ),
            ("ani", MonitorStatus::NotStarted, false, false, None),
        ];
        let mut keys: Vec<SortKey<'_>> = rows
            .iter()
            .map(|(name, status, attention, last, deadline)| SortKey {
                status: *status,
                needs_attention: *attention,
                last_chance: *last,
                deadline_at: *deadline,
                full_name: name,
            })
            .collect();
        keys.sort_by(compare);
        let names: Vec<&str> = keys.iter().map(|k| k.full_name).collect();
        assert_eq!(
            names,
            [
                "Eka", "Dodi", "Citra", "Budi", "ani", "Wati", "Yuni", "Zaki"
            ]
        );
    }

    #[test]
    fn parse_codes_normalizes_and_dedupes() {
        let codes = parse_codes(" abcdef, ABCDEF ,,xyz,K7MP2Q", 10).unwrap();
        let shown: Vec<&str> = codes.iter().map(RequestedCode::as_str).collect();
        assert_eq!(shown, ["ABCDEF", "XYZ", "K7MP2Q"]);
        assert!(matches!(codes[0], RequestedCode::Valid(_)));
        assert!(matches!(codes[1], RequestedCode::Malformed(_)));
        assert!(parse_codes("", 10).unwrap().is_empty());
    }

    #[test]
    fn parse_codes_rejects_more_than_max() {
        let ten = "AAAAAA,BBBBBB,CCCCCC,DDDDDD,EEEEEE,FFFFFF,GGGGGG,HHHHHH,JJJJJJ,KKKKKK";
        assert_eq!(parse_codes(ten, 10).unwrap().len(), 10);
        assert_eq!(
            parse_codes(&format!("{ten},MMMMMM"), 10),
            Err(CodesError::TooMany { max: 10 })
        );
        // Duplicates do not count twice.
        assert_eq!(parse_codes(&format!("{ten},AAAAAA"), 10).unwrap().len(), 10);
    }

    #[test]
    fn malformed_code_is_truncated() {
        let codes = parse_codes(&"x".repeat(100), 10).unwrap();
        assert_eq!(codes[0].as_str().len(), 16);
    }

    #[test]
    fn event_cause_after_violation() {
        assert_eq!(
            MonitorEventCause::after_violation(false),
            MonitorEventCause::Violation
        );
        assert_eq!(
            MonitorEventCause::after_violation(true),
            MonitorEventCause::Submitted
        );
        assert_eq!(
            serde_json::to_string(&MonitorEventCause::PageClosed)
                .ok()
                .as_deref(),
            Some("\"page_closed\"")
        );
    }
}
