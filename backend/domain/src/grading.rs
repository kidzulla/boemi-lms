//! Scoring (`docs/TRD.md` 6.5): single-choice, 100% automatic. Later slices
//! add a `Scorer` per question type (ADR-04); S2 only needs the final score
//! for `finalize_attempt` when a room is closed.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Mirrors the Postgres enum `submit_reason`. Also the wire value in
/// `ExamSubmitResponse` / `ErrorBody.submit_reason`, so the client can show
/// the right message after a submit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SubmitReason {
    Manual,
    TimeUp,
    FocusViolation,
    RoomClosed,
}

impl SubmitReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::TimeUp => "time_up",
            Self::FocusViolation => "focus_violation",
            Self::RoomClosed => "room_closed",
        }
    }
}

impl fmt::Display for SubmitReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("alasan submit tidak dikenal: {0}")]
pub struct UnknownSubmitReason(pub String);

impl FromStr for SubmitReason {
    type Err = UnknownSubmitReason;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "manual" => Ok(Self::Manual),
            "time_up" => Ok(Self::TimeUp),
            "focus_violation" => Ok(Self::FocusViolation),
            "room_closed" => Ok(Self::RoomClosed),
            other => Err(UnknownSubmitReason(other.to_owned())),
        }
    }
}

/// Percentage 0–100, rounded half up; an empty room scores 0.
pub fn score(correct: u32, total: u32) -> u8 {
    if total == 0 {
        return 0;
    }
    let correct = correct.min(total);
    let pct = (f64::from(correct) * 100.0 / f64::from(total)).round();
    u8::try_from(pct as u32).unwrap_or(100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn score_rounds_and_clamps() {
        assert_eq!(score(0, 10), 0);
        assert_eq!(score(10, 10), 100);
        assert_eq!(score(1, 3), 33);
        assert_eq!(score(2, 3), 67);
        assert_eq!(score(0, 0), 0);
        assert_eq!(
            score(12, 10),
            100,
            "jawaban benar tidak bisa melebihi total"
        );
    }

    #[test]
    fn submit_reason_round_trips() {
        for r in [
            SubmitReason::Manual,
            SubmitReason::TimeUp,
            SubmitReason::FocusViolation,
            SubmitReason::RoomClosed,
        ] {
            assert_eq!(r.as_str().parse::<SubmitReason>().unwrap(), r);
        }
        assert!("other".parse::<SubmitReason>().is_err());
    }
}
