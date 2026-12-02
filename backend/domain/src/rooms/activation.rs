//! Activation readiness (FR-06) and status transitions (FR-05, PRD 8.3).
//! Pure checks: the service feeds counts from the database and maps the
//! result to `ROOM_NOT_READY` / `ROOM_LOCKED`.

use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    error::{DomainError, ErrorCode},
    rooms::room::{OPTIONS_MIN, RoomLimits, RoomStatus},
};

/// Counts the service collects per question (one `GROUP BY` query).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuestionReadiness {
    pub id: Uuid,
    /// 1-based position shown to the teacher.
    pub position: u32,
    pub option_count: usize,
    pub correct_count: usize,
}

/// Why a room cannot be activated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoomProblemKind {
    NoQuestions,
    NoKey,
    MultipleKeys,
    TooFewOptions,
    TooManyOptions,
}

/// One entry of the `problems` list carried by `409 ROOM_NOT_READY`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct RoomProblem {
    /// `null` for room-level problems (`no_questions`).
    pub question_id: Option<Uuid>,
    /// Nomor soal (1-based); `null` untuk masalah tingkat room.
    pub position: Option<u32>,
    pub problem: RoomProblemKind,
    /// Pesan untuk guru, mis. "Soal 3 belum punya kunci jawaban".
    #[schema(example = "Soal 3 belum punya kunci jawaban")]
    pub message: String,
}

pub const NO_QUESTIONS_MESSAGE: &str = "Belum ada soal";

/// FR-06: at least one question; every question has `OPTIONS_MIN`..=`max_options`
/// options and exactly one key. Returns every problem so the UI can list them.
pub fn check_ready(
    questions: &[QuestionReadiness],
    limits: &RoomLimits,
) -> Result<(), Vec<RoomProblem>> {
    if questions.is_empty() {
        return Err(vec![RoomProblem {
            question_id: None,
            position: None,
            problem: RoomProblemKind::NoQuestions,
            message: NO_QUESTIONS_MESSAGE.to_owned(),
        }]);
    }
    let mut problems = Vec::new();
    for q in questions {
        let kind = if q.option_count < OPTIONS_MIN {
            Some(RoomProblemKind::TooFewOptions)
        } else if q.option_count > limits.max_options {
            Some(RoomProblemKind::TooManyOptions)
        } else if q.correct_count == 0 {
            Some(RoomProblemKind::NoKey)
        } else if q.correct_count > 1 {
            Some(RoomProblemKind::MultipleKeys)
        } else {
            None
        };
        if let Some(problem) = kind {
            let message = match problem {
                RoomProblemKind::NoQuestions => NO_QUESTIONS_MESSAGE.to_owned(),
                RoomProblemKind::NoKey => format!("Soal {} belum punya kunci jawaban", q.position),
                RoomProblemKind::MultipleKeys => {
                    format!("Soal {} punya lebih dari satu kunci jawaban", q.position)
                }
                RoomProblemKind::TooFewOptions => {
                    format!("Soal {} kurang dari {OPTIONS_MIN} opsi", q.position)
                }
                RoomProblemKind::TooManyOptions => {
                    format!("Soal {} lebih dari {} opsi", q.position, limits.max_options)
                }
            };
            problems.push(RoomProblem {
                question_id: Some(q.id),
                position: Some(q.position),
                problem,
                message,
            });
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

pub const ALREADY_ACTIVE_MESSAGE: &str = "Room sudah aktif";
pub const ALREADY_CLOSED_MESSAGE: &str = "Room sudah ditutup";
pub const CLOSED_CANNOT_ACTIVATE_MESSAGE: &str =
    "Room sudah ditutup dan tidak bisa diaktifkan lagi";
pub const STILL_DRAFT_MESSAGE: &str = "Room belum diaktifkan";
pub const HAS_ATTEMPTS_MESSAGE: &str =
    "Room sudah dikerjakan siswa, tidak bisa dikembalikan ke Draf. Tutup room atau duplikat.";

fn locked(message: &str) -> DomainError {
    DomainError::with_message(ErrorCode::RoomLocked, message)
}

/// Draf → Aktif only.
pub fn ensure_can_activate(status: RoomStatus) -> Result<(), DomainError> {
    match status {
        RoomStatus::Draft => Ok(()),
        RoomStatus::Active => Err(locked(ALREADY_ACTIVE_MESSAGE)),
        RoomStatus::Closed => Err(locked(CLOSED_CANNOT_ACTIVATE_MESSAGE)),
    }
}

/// Aktif → Draf only while nobody has started (PRD 8.3).
pub fn ensure_can_deactivate(status: RoomStatus, attempt_count: i64) -> Result<(), DomainError> {
    match status {
        RoomStatus::Draft => Err(locked(STILL_DRAFT_MESSAGE)),
        RoomStatus::Closed => Err(locked(ALREADY_CLOSED_MESSAGE)),
        RoomStatus::Active if attempt_count > 0 => Err(locked(HAS_ATTEMPTS_MESSAGE)),
        RoomStatus::Active => Ok(()),
    }
}

/// Aktif → Ditutup only.
pub fn ensure_can_close(status: RoomStatus) -> Result<(), DomainError> {
    match status {
        RoomStatus::Active => Ok(()),
        RoomStatus::Draft => Err(locked(STILL_DRAFT_MESSAGE)),
        RoomStatus::Closed => Err(locked(ALREADY_CLOSED_MESSAGE)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(position: u32, option_count: usize, correct_count: usize) -> QuestionReadiness {
        QuestionReadiness {
            id: Uuid::now_v7(),
            position,
            option_count,
            correct_count,
        }
    }

    #[test]
    fn empty_room_is_not_ready() {
        let err = check_ready(&[], &RoomLimits::default()).unwrap_err();
        assert_eq!(err.len(), 1);
        assert_eq!(err[0].problem, RoomProblemKind::NoQuestions);
        assert_eq!(err[0].message, "Belum ada soal");
        assert!(err[0].question_id.is_none());
    }

    #[test]
    fn valid_room_is_ready() {
        assert!(check_ready(&[q(1, 2, 1), q(2, 5, 1)], &RoomLimits::default()).is_ok());
    }

    #[test]
    fn lists_every_problem_in_order() {
        let qs = [q(1, 3, 1), q(2, 3, 0), q(3, 3, 2), q(4, 1, 1), q(5, 6, 1)];
        let err = check_ready(&qs, &RoomLimits::default()).unwrap_err();
        let kinds: Vec<_> = err.iter().map(|p| p.problem).collect();
        assert_eq!(
            kinds,
            [
                RoomProblemKind::NoKey,
                RoomProblemKind::MultipleKeys,
                RoomProblemKind::TooFewOptions,
                RoomProblemKind::TooManyOptions
            ]
        );
        assert_eq!(err[0].message, "Soal 2 belum punya kunci jawaban");
        assert_eq!(err[0].question_id, Some(qs[1].id));
        assert_eq!(err[0].position, Some(2));
        assert_eq!(err[1].message, "Soal 3 punya lebih dari satu kunci jawaban");
        assert_eq!(err[2].message, "Soal 4 kurang dari 2 opsi");
        assert_eq!(err[3].message, "Soal 5 lebih dari 5 opsi");
    }

    #[test]
    fn option_limit_follows_config() {
        let limits = RoomLimits {
            max_questions: 10,
            max_options: 4,
        };
        let err = check_ready(&[q(1, 5, 1)], &limits).unwrap_err();
        assert_eq!(err[0].problem, RoomProblemKind::TooManyOptions);
    }

    #[test]
    fn activation_only_from_draft() {
        assert!(ensure_can_activate(RoomStatus::Draft).is_ok());
        let err = ensure_can_activate(RoomStatus::Active).unwrap_err();
        assert_eq!(err.code, ErrorCode::RoomLocked);
        assert_eq!(err.message, ALREADY_ACTIVE_MESSAGE);
        assert_eq!(
            ensure_can_activate(RoomStatus::Closed).unwrap_err().message,
            CLOSED_CANNOT_ACTIVATE_MESSAGE
        );
    }

    #[test]
    fn deactivation_only_from_active_without_attempts() {
        assert!(ensure_can_deactivate(RoomStatus::Active, 0).is_ok());
        let err = ensure_can_deactivate(RoomStatus::Active, 1).unwrap_err();
        assert_eq!(err.code, ErrorCode::RoomLocked);
        assert_eq!(err.message, HAS_ATTEMPTS_MESSAGE);
        assert_eq!(
            ensure_can_deactivate(RoomStatus::Draft, 0)
                .unwrap_err()
                .message,
            STILL_DRAFT_MESSAGE
        );
        assert_eq!(
            ensure_can_deactivate(RoomStatus::Closed, 0)
                .unwrap_err()
                .message,
            ALREADY_CLOSED_MESSAGE
        );
    }

    #[test]
    fn close_only_from_active() {
        assert!(ensure_can_close(RoomStatus::Active).is_ok());
        assert_eq!(
            ensure_can_close(RoomStatus::Draft).unwrap_err().message,
            STILL_DRAFT_MESSAGE
        );
        assert_eq!(
            ensure_can_close(RoomStatus::Closed).unwrap_err().message,
            ALREADY_CLOSED_MESSAGE
        );
    }
}
