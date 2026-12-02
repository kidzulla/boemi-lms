//! First-run wizard input rules (ADR-08). Token comparison and the
//! "only once" guarantee live in the service/database layer; this module only
//! validates the form fields.

use crate::{
    auth::validate_new_password,
    error::{DomainError, FieldError},
};

pub const SCHOOL_NAME_MAX_CHARS: usize = 200;
pub const FULL_NAME_MAX_CHARS: usize = 100;
pub const USERNAME_MIN_CHARS: usize = 3;
pub const USERNAME_MAX_CHARS: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupInput<'a> {
    pub school_name: &'a str,
    pub admin_full_name: &'a str,
    pub admin_username: &'a str,
    pub admin_password: &'a str,
}

/// Validates every field and returns `VALIDATION_ERROR` with per-field
/// messages, or `WEAK_PASSWORD` when only the password is wrong.
pub fn validate_setup_input(input: &SetupInput<'_>) -> Result<(), DomainError> {
    let mut fields = Vec::new();

    if let Err(message) = validate_required_text(input.school_name, SCHOOL_NAME_MAX_CHARS) {
        fields.push(FieldError::new("school_name", message));
    }
    if let Err(message) = validate_required_text(input.admin_full_name, FULL_NAME_MAX_CHARS) {
        fields.push(FieldError::new("admin_full_name", message));
    }
    if let Err(message) = validate_username(input.admin_username) {
        fields.push(FieldError::new("admin_username", message));
    }

    if !fields.is_empty() {
        return Err(DomainError::validation(fields));
    }
    validate_new_password(input.admin_password)
}

/// Non-empty after trimming and at most `max_chars` characters.
pub fn validate_required_text(value: &str, max_chars: usize) -> Result<(), String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err("Wajib diisi".to_owned());
    }
    if trimmed.chars().count() > max_chars {
        return Err(format!("Maksimal {max_chars} karakter"));
    }
    Ok(())
}

/// Username: 3–32 karakter, huruf kecil/angka/titik/garis bawah/strip,
/// diawali huruf atau angka (FR-46: unik per instalasi dijaga database).
pub fn validate_username(value: &str) -> Result<(), String> {
    let count = value.chars().count();
    if !(USERNAME_MIN_CHARS..=USERNAME_MAX_CHARS).contains(&count) {
        return Err(format!(
            "Username {USERNAME_MIN_CHARS}–{USERNAME_MAX_CHARS} karakter"
        ));
    }
    let valid_chars = value
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'));
    let valid_start = value
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric());
    if !valid_chars || !valid_start {
        return Err("Username hanya huruf kecil, angka, titik, garis bawah, atau strip".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorCode;

    fn valid() -> SetupInput<'static> {
        SetupInput {
            school_name: "SMP Nusantara 1",
            admin_full_name: "Operator Sekolah",
            admin_username: "admin.sekolah",
            admin_password: "rahasia-kuat",
        }
    }

    #[test]
    fn accepts_valid_input() {
        assert!(validate_setup_input(&valid()).is_ok());
    }

    #[test]
    fn reports_every_invalid_field() {
        let err = validate_setup_input(&SetupInput {
            school_name: "   ",
            admin_full_name: "",
            admin_username: "A",
            admin_password: "ok",
        })
        .unwrap_err();
        assert_eq!(err.code, ErrorCode::ValidationError);
        let names: Vec<_> = err.fields.iter().map(|f| f.field.as_str()).collect();
        assert_eq!(names, ["school_name", "admin_full_name", "admin_username"]);
    }

    #[test]
    fn weak_password_only_when_other_fields_are_fine() {
        let err = validate_setup_input(&SetupInput {
            admin_password: "pendek",
            ..valid()
        })
        .unwrap_err();
        assert_eq!(err.code, ErrorCode::WeakPassword);
    }

    #[test]
    fn username_rules() {
        assert!(validate_username("budi_7a").is_ok());
        assert!(validate_username("Budi").is_err(), "huruf besar ditolak");
        assert!(validate_username("bu di").is_err(), "spasi ditolak");
        assert!(
            validate_username(".budi").is_err(),
            "harus diawali huruf/angka"
        );
        assert!(validate_username("ab").is_err());
        assert!(validate_username(&"a".repeat(33)).is_err());
    }
}
