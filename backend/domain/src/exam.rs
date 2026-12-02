//! Student-side exam rules (`docs/TRD.md` 6.2, 6.3, ADR-05): the per-student
//! question/option order is drawn once when the attempt is created and stored,
//! so reloads show the same order; autosave sequence numbers must increase.
//! Randomness is injected so this stays pure and deterministic in tests.

pub mod history;
pub mod violation;

use std::collections::HashMap;

use uuid::Uuid;

pub use history::{HistoryStatus, UnknownHistoryStatus, history_status};
pub use violation::{
    AmnestyFacts, AmnestyKind, AmnestyRefusal, FOCUS_LIMIT_DEFAULT, FOCUS_LIMIT_MAX,
    FOCUS_LIMIT_MIN, FOCUS_LIMIT_ONLY_UP_MESSAGE, FOCUS_LIMIT_RANGE_MESSAGE, FocusLimitChange,
    FocusLimitError, ViolationDecision, ViolationKind, active_violations, amnesty_eligibility,
    check_raise, decide, focus_limit_in_range, is_last_chance,
};

use crate::{DomainError, FieldError};

/// A question with its options in the teacher's order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionLayout {
    pub id: Uuid,
    pub option_ids: Vec<Uuid>,
}

/// What `attempts.question_order` / `attempts.option_order` store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arrangement {
    pub question_order: Vec<Uuid>,
    /// Option ids per question, in the order this student sees them.
    pub option_order: HashMap<Uuid, Vec<Uuid>>,
}

/// Fisher–Yates with an injected index source: `pick(n)` returns a value in
/// `0..n`. Callers pass a CSPRNG; tests pass a counter.
fn shuffle<T>(items: &mut [T], pick: &mut impl FnMut(usize) -> usize) {
    for i in (1..items.len()).rev() {
        let j = pick(i + 1).min(i);
        items.swap(i, j);
    }
}

/// Decides the order a student sees (FR-04). With both flags off the stored
/// order equals the teacher's order, so one code path serves every room.
pub fn arrange(
    questions: &[QuestionLayout],
    shuffle_questions: bool,
    shuffle_options: bool,
    pick: &mut impl FnMut(usize) -> usize,
) -> Arrangement {
    let mut question_order: Vec<Uuid> = questions.iter().map(|q| q.id).collect();
    if shuffle_questions {
        shuffle(&mut question_order, pick);
    }
    let option_order = questions
        .iter()
        .map(|q| {
            let mut ids = q.option_ids.clone();
            if shuffle_options {
                shuffle(&mut ids, pick);
            }
            (q.id, ids)
        })
        .collect();
    Arrangement {
        question_order,
        option_order,
    }
}

pub const CLIENT_SEQ_MESSAGE: &str = "client_seq harus bilangan bulat positif";
pub const OPTION_INVALID_MESSAGE: &str = "Opsi tidak termasuk soal ini";

/// Checks one autosave (`docs/TRD.md` 6.3): the question must belong to the
/// attempt and the option to that question; `client_seq` must be positive.
pub fn validate_answer(
    option_order: &HashMap<Uuid, Vec<Uuid>>,
    question_id: Uuid,
    option_id: Uuid,
    client_seq: i64,
) -> Result<(), DomainError> {
    let mut fields = Vec::new();
    if client_seq < 1 {
        fields.push(FieldError::new("client_seq", CLIENT_SEQ_MESSAGE));
    }
    match option_order.get(&question_id) {
        Some(ids) if ids.contains(&option_id) => {}
        _ => fields.push(FieldError::new("option_id", OPTION_INVALID_MESSAGE)),
    }
    if fields.is_empty() {
        Ok(())
    } else {
        Err(DomainError::validation(fields))
    }
}

/// Whether an autosave or submit still counts, with the network grace period
/// (`AUTOSAVE_GRACE_SECONDS`) applied on top of `deadline_at`.
pub fn within_deadline(
    now: time::OffsetDateTime,
    deadline_at: time::OffsetDateTime,
    grace_seconds: u64,
) -> bool {
    let grace = time::Duration::seconds(i64::try_from(grace_seconds).unwrap_or(i64::MAX));
    now <= deadline_at + grace
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(n_questions: usize, n_options: usize) -> Vec<QuestionLayout> {
        (0..n_questions)
            .map(|_| QuestionLayout {
                id: Uuid::now_v7(),
                option_ids: (0..n_options).map(|_| Uuid::now_v7()).collect(),
            })
            .collect()
    }

    fn is_permutation(a: &[Uuid], b: &[Uuid]) -> bool {
        let mut x = a.to_vec();
        let mut y = b.to_vec();
        x.sort();
        y.sort();
        x == y
    }

    #[test]
    fn without_flags_keeps_teacher_order() {
        let qs = layout(5, 4);
        let mut calls = 0;
        let out = arrange(&qs, false, false, &mut |n| {
            calls += 1;
            n - 1
        });
        assert_eq!(calls, 0, "tanpa flag tidak ada pengacakan");
        assert_eq!(
            out.question_order,
            qs.iter().map(|q| q.id).collect::<Vec<_>>()
        );
        for q in &qs {
            assert_eq!(out.option_order[&q.id], q.option_ids);
        }
    }

    #[test]
    fn shuffles_questions_as_a_permutation() {
        let qs = layout(10, 3);
        // Always pick index 0: rotates the sequence, so the order changes.
        let out = arrange(&qs, true, false, &mut |_| 0);
        let original: Vec<Uuid> = qs.iter().map(|q| q.id).collect();
        assert!(is_permutation(&out.question_order, &original));
        assert_ne!(out.question_order, original);
        for q in &qs {
            assert_eq!(out.option_order[&q.id], q.option_ids, "opsi tidak diacak");
        }
    }

    #[test]
    fn shuffles_options_per_question() {
        let qs = layout(3, 5);
        let out = arrange(&qs, false, true, &mut |_| 0);
        assert_eq!(
            out.question_order,
            qs.iter().map(|q| q.id).collect::<Vec<_>>()
        );
        for q in &qs {
            assert!(is_permutation(&out.option_order[&q.id], &q.option_ids));
            assert_ne!(out.option_order[&q.id], q.option_ids);
        }
    }

    #[test]
    fn pick_values_out_of_range_are_clamped() {
        let qs = layout(4, 2);
        let out = arrange(&qs, true, true, &mut |_| usize::MAX);
        assert!(is_permutation(
            &out.question_order,
            &qs.iter().map(|q| q.id).collect::<Vec<_>>()
        ));
    }

    #[test]
    fn validate_answer_checks_option_and_seq() {
        let qs = layout(2, 3);
        let out = arrange(&qs, false, false, &mut |_| 0);
        let q = &qs[0];
        assert!(validate_answer(&out.option_order, q.id, q.option_ids[1], 1).is_ok());

        let err = validate_answer(&out.option_order, q.id, qs[1].option_ids[0], 1).unwrap_err();
        assert_eq!(err.fields[0].field, "option_id");

        let err =
            validate_answer(&out.option_order, Uuid::now_v7(), q.option_ids[0], 1).unwrap_err();
        assert_eq!(err.fields[0].field, "option_id");

        let err = validate_answer(&out.option_order, q.id, q.option_ids[0], 0).unwrap_err();
        assert_eq!(err.fields[0].field, "client_seq");
    }

    #[test]
    fn deadline_grace_applies() {
        let deadline = time::OffsetDateTime::UNIX_EPOCH + time::Duration::hours(1);
        assert!(within_deadline(deadline, deadline, 3));
        assert!(within_deadline(
            deadline + time::Duration::seconds(3),
            deadline,
            3
        ));
        assert!(!within_deadline(
            deadline + time::Duration::seconds(4),
            deadline,
            3
        ));
    }
}
