//! Focus mode (`docs/TRD.md` 6.4, 6.13, ADR-05, ADR-19, PRD 8.1): the server
//! counts violations; each one below the room's limit warns, the one that
//! reaches it submits the attempt with `focus_violation`. Also the rules of
//! raising the limit and of an amnesty. Pure decision logic; the atomic
//! increment lives in the repository.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Mirrors the Postgres enum `violation_kind` and the wire value in
/// `ExamViolationRequest`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ViolationKind {
    /// `visibilitychange` → hidden longer than `FOCUS_BLUR_THRESHOLD_MS`.
    TabHidden,
    /// Window lost focus (other app) longer than the threshold.
    WindowBlur,
    /// `pagehide` beacon: recorded for the recap only, never counted (a
    /// reload cannot be told apart from closing the tab; PRD 8.2 lets a
    /// disconnected student resume). PM decision S6, deviates from TRD 6.2
    /// step 4 as originally written.
    PageClosed,
}

impl ViolationKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TabHidden => "tab_hidden",
            Self::WindowBlur => "window_blur",
            Self::PageClosed => "page_closed",
        }
    }

    /// Whether this kind adds to `violation_count`; `page_closed` is only
    /// recorded.
    pub const fn is_counted(self) -> bool {
        !matches!(self, Self::PageClosed)
    }
}

impl fmt::Display for ViolationKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("jenis pelanggaran tidak dikenal: {0}")]
pub struct UnknownViolationKind(pub String);

impl FromStr for ViolationKind {
    type Err = UnknownViolationKind;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "tab_hidden" => Ok(Self::TabHidden),
            "window_blur" => Ok(Self::WindowBlur),
            "page_closed" => Ok(Self::PageClosed),
            other => Err(UnknownViolationKind(other.to_owned())),
        }
    }
}

/// Focus-violation limit of a room (ADR-19, S15): the counted violation that
/// reaches the limit submits the attempt. Matches
/// `CHECK (max_focus_violations BETWEEN 2 AND 10)` in
/// `0010_focus_limit_amnesty.sql`. The minimum of 2 keeps one warning before
/// the submit.
pub const FOCUS_LIMIT_MIN: u32 = 2;
pub const FOCUS_LIMIT_MAX: u32 = 10;
/// Rooms created before S15, and new rooms that do not set it (PRD 8.1).
pub const FOCUS_LIMIT_DEFAULT: u32 = 2;
pub const FOCUS_LIMIT_RANGE_MESSAGE: &str = "Isi antara 2 dan 10";
pub const FOCUS_LIMIT_ONLY_UP_MESSAGE: &str = "Batas hanya bisa dinaikkan saat room aktif";

pub const fn focus_limit_in_range(limit: u32) -> bool {
    limit >= FOCUS_LIMIT_MIN && limit <= FOCUS_LIMIT_MAX
}

/// Violations that count toward the limit: every counted violation minus the
/// ones an amnesty forgave. `violation_count` itself never goes down.
pub const fn active_violations(violation_count: i32, violations_forgiven: i32) -> u32 {
    let active = violation_count - violations_forgiven;
    if active < 0 { 0 } else { active as u32 }
}

/// What the server does after `violation_count` reached `count`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViolationDecision {
    /// Show the warning; the timer keeps running.
    Warn,
    /// Submit with `focus_violation` in the same transaction.
    Submit,
}

/// Decides from the new (already incremented) active count and the room's
/// limit. `>=` rather than `==` so inconsistent data still ends the attempt.
pub const fn decide(active: u32, limit: u32) -> ViolationDecision {
    if active >= limit {
        ViolationDecision::Submit
    } else {
        ViolationDecision::Warn
    }
}

/// "Kesempatan terakhir": one more counted violation submits the attempt.
pub const fn is_last_chance(active: u32, limit: u32) -> bool {
    active >= 1 && active + 1 >= limit && active < limit
}

/// A teacher may only raise the limit of an active room (ADR-19): lowering
/// it could end attempts without a new violation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusLimitChange {
    Raise,
    Unchanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusLimitError {
    OutOfRange,
    Lowered,
}

pub const fn check_raise(
    current: u32,
    requested: u32,
) -> Result<FocusLimitChange, FocusLimitError> {
    if !focus_limit_in_range(requested) {
        return Err(FocusLimitError::OutOfRange);
    }
    if requested < current {
        return Err(FocusLimitError::Lowered);
    }
    if requested == current {
        Ok(FocusLimitChange::Unchanged)
    } else {
        Ok(FocusLimitChange::Raise)
    }
}

/// What an amnesty does to an attempt (ADR-19, `docs/TRD.md` 6.13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmnestyKind {
    /// Still working: the active count goes back to 0.
    Reset,
    /// Submitted by `focus_violation`: the attempt is reopened with the
    /// saved answers and the original deadline.
    Reopen,
}

/// Why an amnesty is refused (`409 AMNESTY_NOT_ALLOWED`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmnestyRefusal {
    RoomNotActive,
    /// Still working with nothing to forgive.
    NoActiveViolation,
    /// Sent by the student, by the timer, or by a closed room: final.
    NotSubmittedByViolation,
    /// The student's time is already over; reopening would add time.
    DeadlinePassed,
}

/// The facts [`amnesty_eligibility`] needs, read under the row locks.
#[derive(Debug, Clone, Copy)]
pub struct AmnestyFacts {
    pub room_active: bool,
    pub submitted: bool,
    pub submitted_by_focus_violation: bool,
    pub active_violations: u32,
    /// `now < deadline_at`.
    pub before_deadline: bool,
}

pub const fn amnesty_eligibility(f: &AmnestyFacts) -> Result<AmnestyKind, AmnestyRefusal> {
    if !f.room_active {
        return Err(AmnestyRefusal::RoomNotActive);
    }
    if f.submitted {
        if !f.submitted_by_focus_violation {
            return Err(AmnestyRefusal::NotSubmittedByViolation);
        }
        if !f.before_deadline {
            return Err(AmnestyRefusal::DeadlinePassed);
        }
        return Ok(AmnestyKind::Reopen);
    }
    if !f.before_deadline {
        return Err(AmnestyRefusal::DeadlinePassed);
    }
    if f.active_violations == 0 {
        return Err(AmnestyRefusal::NoActiveViolation);
    }
    Ok(AmnestyKind::Reset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_limit_warns_once_then_submits() {
        assert_eq!(decide(1, FOCUS_LIMIT_DEFAULT), ViolationDecision::Warn);
        assert_eq!(decide(2, FOCUS_LIMIT_DEFAULT), ViolationDecision::Submit);
        assert_eq!(decide(3, FOCUS_LIMIT_DEFAULT), ViolationDecision::Submit);
    }

    #[test]
    fn limit_decides_when_the_attempt_is_submitted() {
        for limit in [3, 10] {
            for active in 1..limit {
                assert_eq!(
                    decide(active, limit),
                    ViolationDecision::Warn,
                    "{active}/{limit}"
                );
            }
            assert_eq!(decide(limit, limit), ViolationDecision::Submit);
            assert_eq!(decide(limit + 1, limit), ViolationDecision::Submit);
        }
    }

    #[test]
    fn active_count_subtracts_forgiven_and_never_goes_negative() {
        assert_eq!(active_violations(0, 0), 0);
        assert_eq!(active_violations(3, 0), 3);
        assert_eq!(active_violations(3, 3), 0);
        assert_eq!(active_violations(5, 3), 2);
        assert_eq!(active_violations(1, 4), 0);
    }

    #[test]
    fn last_chance_is_exactly_one_below_the_limit() {
        assert!(is_last_chance(1, 2));
        assert!(!is_last_chance(0, 2));
        assert!(!is_last_chance(2, 2));
        assert!(!is_last_chance(1, 4));
        assert!(!is_last_chance(2, 4));
        assert!(is_last_chance(3, 4));
        assert!(is_last_chance(9, 10));
    }

    #[test]
    fn limit_range_and_raise_only() {
        assert!(!focus_limit_in_range(1));
        assert!(focus_limit_in_range(2));
        assert!(focus_limit_in_range(10));
        assert!(!focus_limit_in_range(11));
        assert_eq!(check_raise(2, 5), Ok(FocusLimitChange::Raise));
        assert_eq!(check_raise(5, 5), Ok(FocusLimitChange::Unchanged));
        assert_eq!(check_raise(5, 4), Err(FocusLimitError::Lowered));
        assert_eq!(check_raise(5, 11), Err(FocusLimitError::OutOfRange));
        assert_eq!(check_raise(5, 1), Err(FocusLimitError::OutOfRange));
    }

    fn facts() -> AmnestyFacts {
        AmnestyFacts {
            room_active: true,
            submitted: false,
            submitted_by_focus_violation: false,
            active_violations: 1,
            before_deadline: true,
        }
    }

    #[test]
    fn amnesty_resets_a_running_attempt_with_violations() {
        assert_eq!(amnesty_eligibility(&facts()), Ok(AmnestyKind::Reset));
        assert_eq!(
            amnesty_eligibility(&AmnestyFacts {
                active_violations: 0,
                ..facts()
            }),
            Err(AmnestyRefusal::NoActiveViolation)
        );
        assert_eq!(
            amnesty_eligibility(&AmnestyFacts {
                before_deadline: false,
                ..facts()
            }),
            Err(AmnestyRefusal::DeadlinePassed)
        );
    }

    #[test]
    fn amnesty_reopens_only_what_a_violation_submitted_in_time() {
        let sent = AmnestyFacts {
            submitted: true,
            submitted_by_focus_violation: true,
            active_violations: 2,
            ..facts()
        };
        assert_eq!(amnesty_eligibility(&sent), Ok(AmnestyKind::Reopen));
        assert_eq!(
            amnesty_eligibility(&AmnestyFacts {
                submitted_by_focus_violation: false,
                ..sent
            }),
            Err(AmnestyRefusal::NotSubmittedByViolation)
        );
        assert_eq!(
            amnesty_eligibility(&AmnestyFacts {
                before_deadline: false,
                ..sent
            }),
            Err(AmnestyRefusal::DeadlinePassed)
        );
    }

    #[test]
    fn amnesty_needs_an_active_room() {
        assert_eq!(
            amnesty_eligibility(&AmnestyFacts {
                room_active: false,
                ..facts()
            }),
            Err(AmnestyRefusal::RoomNotActive)
        );
    }

    #[test]
    fn kind_round_trips_and_page_closed_is_not_counted() {
        for k in [
            ViolationKind::TabHidden,
            ViolationKind::WindowBlur,
            ViolationKind::PageClosed,
        ] {
            assert_eq!(k.as_str().parse::<ViolationKind>().unwrap(), k);
            assert_eq!(
                serde_json::to_string(&k).unwrap(),
                format!("\"{}\"", k.as_str())
            );
        }
        assert!("other".parse::<ViolationKind>().is_err());
        assert!(ViolationKind::TabHidden.is_counted());
        assert!(ViolationKind::WindowBlur.is_counted());
        assert!(!ViolationKind::PageClosed.is_counted());
    }
}
