//! Question rules (FR-11–FR-13, ADR-04, ADR-07): body text, optional image,
//! 2–5 options each with text and/or image, exactly one key.

use std::collections::HashSet;

use uuid::Uuid;

use crate::{
    error::{DomainError, FieldError},
    rooms::room::{OPTIONS_MIN, RoomLimits},
};

pub const BODY_MAX_CHARS: usize = 2000;
pub const OPTION_BODY_MAX_CHARS: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionInput<'a> {
    pub body: Option<&'a str>,
    pub image_key: Option<&'a str>,
    pub is_correct: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionInput<'a> {
    pub body: &'a str,
    pub image_key: Option<&'a str>,
    pub options: &'a [OptionInput<'a>],
}

fn is_blank(value: Option<&str>) -> bool {
    value.is_none_or(|v| v.trim().is_empty())
}

/// Validates one question. `image_key` existence is checked by the service
/// against the `images` table.
pub fn validate_question(
    input: &QuestionInput<'_>,
    limits: &RoomLimits,
) -> Result<(), DomainError> {
    let mut fields = Vec::new();
    let body = input.body.trim();
    if body.is_empty() {
        fields.push(FieldError::new("body", "Teks soal wajib diisi"));
    } else if body.chars().count() > BODY_MAX_CHARS {
        fields.push(FieldError::new(
            "body",
            format!("Maksimal {BODY_MAX_CHARS} karakter"),
        ));
    }

    let n = input.options.len();
    if n < OPTIONS_MIN || n > limits.max_options {
        fields.push(FieldError::new(
            "options",
            format!(
                "Soal harus punya {OPTIONS_MIN}–{} opsi jawaban",
                limits.max_options
            ),
        ));
    }
    for (i, opt) in input.options.iter().enumerate() {
        if is_blank(opt.body) && is_blank(opt.image_key) {
            fields.push(FieldError::new(
                format!("options[{i}].body"),
                "Opsi harus berisi teks atau gambar",
            ));
        } else if opt
            .body
            .is_some_and(|b| b.chars().count() > OPTION_BODY_MAX_CHARS)
        {
            fields.push(FieldError::new(
                format!("options[{i}].body"),
                format!("Maksimal {OPTION_BODY_MAX_CHARS} karakter"),
            ));
        }
    }
    let keys = input.options.iter().filter(|o| o.is_correct).count();
    if keys != 1 {
        fields.push(FieldError::new(
            "options",
            "Tandai tepat satu kunci jawaban",
        ));
    }

    if fields.is_empty() {
        Ok(())
    } else {
        Err(DomainError::validation(fields))
    }
}

/// `requested` must be a permutation of `current` (FR-13 reorder).
pub fn validate_order(current: &[Uuid], requested: &[Uuid]) -> Result<(), DomainError> {
    let unique: HashSet<&Uuid> = requested.iter().collect();
    let current_set: HashSet<&Uuid> = current.iter().collect();
    if unique.len() != requested.len() || requested.len() != current.len() || unique != current_set
    {
        return Err(DomainError::validation(vec![FieldError::new(
            "question_ids",
            "Urutan harus memuat setiap soal tepat satu kali",
        )]));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opt(body: &'static str, correct: bool) -> OptionInput<'static> {
        OptionInput {
            body: Some(body),
            image_key: None,
            is_correct: correct,
        }
    }

    fn field_names(err: &DomainError) -> Vec<&str> {
        err.fields.iter().map(|f| f.field.as_str()).collect()
    }

    #[test]
    fn valid_question_passes() {
        let options = [opt("5/4", true), opt("4/6", false), opt("1", false)];
        let q = QuestionInput {
            body: "Hasil dari 3/4 + 1/2 adalah …",
            image_key: None,
            options: &options,
        };
        assert!(validate_question(&q, &RoomLimits::default()).is_ok());
    }

    #[test]
    fn option_count_follows_limits() {
        let one = [opt("a", true)];
        let q = QuestionInput {
            body: "Soal",
            image_key: None,
            options: &one,
        };
        let err = validate_question(&q, &RoomLimits::default()).unwrap_err();
        assert_eq!(field_names(&err), ["options"]);

        let six: Vec<_> = (0..6).map(|i| opt("x", i == 0)).collect();
        let q = QuestionInput {
            body: "Soal",
            image_key: None,
            options: &six,
        };
        let err = validate_question(&q, &RoomLimits::default()).unwrap_err();
        assert_eq!(err.fields[0].message, "Soal harus punya 2–5 opsi jawaban");

        let limits = RoomLimits {
            max_questions: 100,
            max_options: 6,
        };
        assert!(
            validate_question(&q, &limits).is_ok(),
            "batas dari konfigurasi"
        );
    }

    #[test]
    fn exactly_one_key_required() {
        let none = [opt("a", false), opt("b", false)];
        let q = QuestionInput {
            body: "Soal",
            image_key: None,
            options: &none,
        };
        let err = validate_question(&q, &RoomLimits::default()).unwrap_err();
        assert_eq!(err.fields[0].message, "Tandai tepat satu kunci jawaban");

        let two = [opt("a", true), opt("b", true)];
        let q = QuestionInput {
            body: "Soal",
            image_key: None,
            options: &two,
        };
        assert!(validate_question(&q, &RoomLimits::default()).is_err());
    }

    #[test]
    fn option_needs_text_or_image() {
        let options = [
            OptionInput {
                body: Some("  "),
                image_key: None,
                is_correct: true,
            },
            OptionInput {
                body: None,
                image_key: Some("questions/abc/full.webp"),
                is_correct: false,
            },
        ];
        let q = QuestionInput {
            body: "Soal",
            image_key: None,
            options: &options,
        };
        let err = validate_question(&q, &RoomLimits::default()).unwrap_err();
        assert_eq!(field_names(&err), ["options[0].body"]);
    }

    #[test]
    fn body_required_and_bounded() {
        let options = [opt("a", true), opt("b", false)];
        let q = QuestionInput {
            body: " ",
            image_key: None,
            options: &options,
        };
        let err = validate_question(&q, &RoomLimits::default()).unwrap_err();
        assert_eq!(err.fields[0].message, "Teks soal wajib diisi");
        let long = "x".repeat(BODY_MAX_CHARS + 1);
        let q = QuestionInput {
            body: &long,
            image_key: None,
            options: &options,
        };
        assert_eq!(
            field_names(&validate_question(&q, &RoomLimits::default()).unwrap_err()),
            ["body"]
        );
    }

    #[test]
    fn order_must_be_a_full_permutation() {
        let a = Uuid::now_v7();
        let b = Uuid::now_v7();
        let c = Uuid::now_v7();
        assert!(validate_order(&[a, b, c], &[c, a, b]).is_ok());
        assert!(validate_order(&[a, b, c], &[a, b]).is_err(), "kurang");
        assert!(validate_order(&[a, b, c], &[a, b, b]).is_err(), "ganda");
        assert!(validate_order(&[a, b], &[a, b, c]).is_err(), "id asing");
    }
}
