//! Validation rules for super admin master data and accounts
//! (`docs/TRD.md` 4, 6.10; PRD FR-42–FR-46). Pure functions; uniqueness is
//! enforced by the database and mapped to field errors in the service layer.

use crate::{
    error::{DomainError, FieldError},
    setup::{FULL_NAME_MAX_CHARS, validate_required_text, validate_username},
};

pub const CLASS_NAME_MAX_CHARS: usize = 50;
pub const SUBJECT_NAME_MAX_CHARS: usize = 100;
pub const NISN_DIGITS: usize = 10;

/// Trims and collapses internal whitespace so "7A " and "7A" are the same.
pub fn normalize_name(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `YYYY/YYYY+1`, e.g. `2026/2027`.
pub fn validate_academic_year(value: &str) -> Result<(), String> {
    let value = value.trim();
    let parts: Vec<&str> = value.split('/').collect();
    let [start, end] = parts.as_slice() else {
        return Err("Format tahun ajaran: 2026/2027".to_owned());
    };
    let (Ok(start), Ok(end)) = (start.parse::<u32>(), end.parse::<u32>()) else {
        return Err("Format tahun ajaran: 2026/2027".to_owned());
    };
    if start.to_string().len() != 4 || end != start + 1 {
        return Err("Format tahun ajaran: 2026/2027".to_owned());
    }
    Ok(())
}

pub fn validate_class_name(value: &str) -> Result<(), String> {
    validate_required_text(value, CLASS_NAME_MAX_CHARS)
}

pub fn validate_subject_name(value: &str) -> Result<(), String> {
    validate_required_text(value, SUBJECT_NAME_MAX_CHARS)
}

/// Exactly ten ASCII digits (PRD FR-44). NISN itself is optional; callers
/// pass only a non-empty value (see [`normalize_nisn`]).
pub fn validate_nisn(value: &str) -> Result<(), String> {
    let value = value.trim();
    if value.chars().count() != NISN_DIGITS || !value.chars().all(|c| c.is_ascii_digit()) {
        return Err("NISN harus 10 angka.".to_owned());
    }
    Ok(())
}

/// Trims a submitted NISN; blank means "not known yet" and is stored as NULL.
pub fn normalize_nisn(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

pub fn validate_full_name(value: &str) -> Result<(), String> {
    validate_required_text(value, FULL_NAME_MAX_CHARS)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassInput<'a> {
    pub name: &'a str,
    pub academic_year: &'a str,
}

pub fn validate_class(input: &ClassInput<'_>) -> Result<(), DomainError> {
    let mut fields = Vec::new();
    if let Err(m) = validate_class_name(input.name) {
        fields.push(FieldError::new("name", m));
    }
    if let Err(m) = validate_academic_year(input.academic_year) {
        fields.push(FieldError::new("academic_year", m));
    }
    finish(fields)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TeacherInput<'a> {
    pub full_name: &'a str,
    pub username: &'a str,
}

pub fn validate_teacher(input: &TeacherInput<'_>) -> Result<(), DomainError> {
    let mut fields = Vec::new();
    if let Err(m) = validate_full_name(input.full_name) {
        fields.push(FieldError::new("full_name", m));
    }
    if let Err(m) = validate_username(input.username) {
        fields.push(FieldError::new("username", m));
    }
    finish(fields)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudentInput<'a> {
    pub full_name: &'a str,
    /// `None` = NISN belum diketahui (boleh kosong, diisi kemudian).
    pub nisn: Option<&'a str>,
    pub username: &'a str,
}

pub fn validate_student(input: &StudentInput<'_>) -> Result<(), DomainError> {
    let mut fields = Vec::new();
    if let Err(m) = validate_full_name(input.full_name) {
        fields.push(FieldError::new("full_name", m));
    }
    if let Some(Err(m)) = input.nisn.map(validate_nisn) {
        fields.push(FieldError::new("nisn", m));
    }
    if let Err(m) = validate_username(input.username) {
        fields.push(FieldError::new("username", m));
    }
    finish(fields)
}

fn finish(fields: Vec<FieldError>) -> Result<(), DomainError> {
    if fields.is_empty() {
        Ok(())
    } else {
        Err(DomainError::validation(fields))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorCode;

    #[test]
    fn academic_year_must_be_consecutive() {
        assert!(validate_academic_year("2026/2027").is_ok());
        assert!(validate_academic_year("2026/2028").is_err());
        assert!(validate_academic_year("2026").is_err());
        assert!(validate_academic_year("26/27").is_err());
    }

    #[test]
    fn nisn_is_exactly_ten_digits() {
        assert!(validate_nisn("0112345671").is_ok());
        assert!(
            validate_nisn(" 0112345671 ").is_ok(),
            "spasi di ujung dipangkas"
        );
        assert_eq!(
            validate_nisn("011234567").unwrap_err(),
            "NISN harus 10 angka."
        );
        assert!(validate_nisn("01123456712").is_err());
        assert!(validate_nisn("belajar-rajin7").is_err());
        assert!(validate_nisn("٠١١٢٣٤٥٦٧١").is_err(), "hanya digit ASCII");
    }

    #[test]
    fn normalize_collapses_whitespace() {
        assert_eq!(normalize_name("  7A  "), "7A");
        assert_eq!(normalize_name("Bahasa   Indonesia "), "Bahasa Indonesia");
    }

    #[test]
    fn student_validation_lists_every_field() {
        let err = validate_student(&StudentInput {
            full_name: " ",
            nisn: Some("12"),
            username: "Hana Kartika",
        })
        .unwrap_err();
        assert_eq!(err.code, ErrorCode::ValidationError);
        let names: Vec<_> = err.fields.iter().map(|f| f.field.as_str()).collect();
        assert_eq!(names, ["full_name", "nisn", "username"]);
    }

    #[test]
    fn nisn_is_optional() {
        assert_eq!(normalize_nisn("   "), None);
        assert_eq!(
            normalize_nisn(" 0112345671 ").as_deref(),
            Some("0112345671")
        );
        assert!(
            validate_student(&StudentInput {
                full_name: "Hana Kartika",
                nisn: None,
                username: "hana.kartika",
            })
            .is_ok()
        );
    }

    #[test]
    fn class_validation() {
        assert!(
            validate_class(&ClassInput {
                name: "7A",
                academic_year: "2026/2027"
            })
            .is_ok()
        );
        let long = "x".repeat(51);
        let err = validate_class(&ClassInput {
            name: &long,
            academic_year: "2026/2027",
        })
        .unwrap_err();
        assert_eq!(err.fields[0].field, "name");
    }
}
