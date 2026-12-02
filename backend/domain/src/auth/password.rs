//! Password policy for accounts created or reset by the super admin (ADR-12).
//!
//! Keputusan PM di S1 (lihat `S1-handover.md`): aturan dipersempit menjadi
//! hanya panjang minimal 8 karakter. Pengecekan "sama dengan username/NISN"
//! dan daftar password umum yang masih tertulis di TRD/PRD dihapus; dokumen
//! diperbarui di S2.

use crate::error::{DomainError, ErrorCode};

/// Minimum length counted in Unicode scalar values, not bytes.
pub const MIN_PASSWORD_CHARS: usize = 8;

/// Rejects a new password with `WEAK_PASSWORD` when it is shorter than
/// [`MIN_PASSWORD_CHARS`].
pub fn validate_new_password(password: &str) -> Result<(), DomainError> {
    if password.chars().count() < MIN_PASSWORD_CHARS {
        return Err(DomainError::new(ErrorCode::WeakPassword));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_short_passwords() {
        let err = validate_new_password("1234567").unwrap_err();
        assert_eq!(err.code, ErrorCode::WeakPassword);
        assert_eq!(err.message, "Password minimal 8 karakter.");
        assert_eq!(
            validate_new_password("").unwrap_err().code,
            ErrorCode::WeakPassword
        );
    }

    #[test]
    fn accepts_eight_or_more_characters() {
        assert!(validate_new_password("12345678").is_ok());
        assert!(validate_new_password("kata sandi panjang").is_ok());
    }

    #[test]
    fn counts_characters_not_bytes() {
        // 8 karakter multibyte = 16 byte; tetap lolos karena dihitung per karakter.
        assert!(validate_new_password("ééééééé").is_err());
        assert!(validate_new_password("éééééééé").is_ok());
    }

    #[test]
    fn username_or_common_words_are_no_longer_rejected() {
        // Penyimpangan yang disengaja dari TRD ADR-12 (keputusan PM, S1).
        assert!(validate_new_password("password").is_ok());
        assert!(validate_new_password("budi1234").is_ok());
    }
}
