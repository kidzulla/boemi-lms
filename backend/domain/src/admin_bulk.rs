//! Pure checks for bulk student import and bulk update (`docs/TRD.md` 6.12,
//! S14). Row-level format rules are the same ones a single student goes
//! through; this module adds the checks that only exist across rows of one
//! request. Conflicts with rows already in the database are found by the
//! service layer.

use std::collections::HashMap;

use crate::{
    admin::{validate_full_name, validate_nisn},
    auth::validate_new_password,
    setup::validate_username,
};

/// Rows accepted by `POST /admin/students/import` with `dry_run: true`.
pub const IMPORT_MAX_DRY_RUN: usize = 1000;
/// Rows accepted per saving request; every row costs one Argon2 hash.
pub const IMPORT_MAX_COMMIT: usize = 25;
/// Rows accepted by `POST /admin/students/bulk-update` (no hashing).
pub const BULK_UPDATE_MAX: usize = 1000;

pub const DUPLICATE_USERNAME_MESSAGE: &str = "Username dipakai lebih dari satu baris.";
pub const DUPLICATE_NISN_MESSAGE: &str = "NISN dipakai lebih dari satu baris.";

/// One problem found in row `index` (0-based, request order).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowError {
    pub index: usize,
    pub field: &'static str,
    pub message: String,
}

impl RowError {
    pub fn new(index: usize, field: &'static str, message: impl Into<String>) -> Self {
        Self {
            index,
            field,
            message: message.into(),
        }
    }
}

/// A new student, already trimmed; `nisn` is `None` when blank.
#[derive(Debug, Clone, Copy)]
pub struct ImportRow<'a> {
    pub full_name: &'a str,
    pub nisn: Option<&'a str>,
    pub username: &'a str,
    pub password: &'a str,
}

/// Changes for an existing student, keyed by username. `None` = keep.
/// `nisn` carries only a new non-blank value (clearing needs no check).
#[derive(Debug, Clone, Copy)]
pub struct UpdateRow<'a> {
    pub username: &'a str,
    pub full_name: Option<&'a str>,
    pub nisn: Option<&'a str>,
}

/// `Err(message)` unless `len` is within `1..=max`.
pub fn check_row_count(len: usize, max: usize) -> Result<(), String> {
    if len == 0 || len > max {
        return Err(format!("Jumlah baris harus 1–{max}."));
    }
    Ok(())
}

/// Indexes of every row whose key also appears in another row. Rows with
/// `None` never collide. Result is sorted ascending.
pub fn duplicate_indexes<I>(keys: I) -> Vec<usize>
where
    I: IntoIterator<Item = Option<String>>,
{
    let mut seen: HashMap<String, Vec<usize>> = HashMap::new();
    for (index, key) in keys.into_iter().enumerate() {
        if let Some(key) = key {
            seen.entry(key).or_default().push(index);
        }
    }
    let mut out: Vec<usize> = seen
        .into_values()
        .filter(|rows| rows.len() > 1)
        .flatten()
        .collect();
    out.sort_unstable();
    out
}

/// Format rules per row plus duplicates of username (case-insensitive) and
/// NISN across the rows of one import request.
pub fn check_import_rows(rows: &[ImportRow<'_>]) -> Vec<RowError> {
    let mut errors = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        if let Err(m) = validate_full_name(row.full_name) {
            errors.push(RowError::new(index, "full_name", m));
        }
        if let Some(Err(m)) = row.nisn.map(validate_nisn) {
            errors.push(RowError::new(index, "nisn", m));
        }
        if let Err(m) = validate_username(row.username) {
            errors.push(RowError::new(index, "username", m));
        }
        if let Err(e) = validate_new_password(row.password) {
            errors.push(RowError::new(index, "password", e.message));
        }
    }
    for index in duplicate_indexes(rows.iter().map(|r| Some(r.username.to_lowercase()))) {
        errors.push(RowError::new(index, "username", DUPLICATE_USERNAME_MESSAGE));
    }
    for index in duplicate_indexes(rows.iter().map(|r| r.nisn.map(str::to_owned))) {
        errors.push(RowError::new(index, "nisn", DUPLICATE_NISN_MESSAGE));
    }
    errors
}

/// Format rules for the changed fields plus a username listed twice.
/// Whether the username belongs to a student, and NISN conflicts in the
/// final state, are checked by the service (they need the database).
pub fn check_update_rows(rows: &[UpdateRow<'_>]) -> Vec<RowError> {
    let mut errors = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        if row.username.trim().is_empty() {
            errors.push(RowError::new(index, "username", "Wajib diisi"));
        }
        if let Some(Err(m)) = row.full_name.map(validate_full_name) {
            errors.push(RowError::new(index, "full_name", m));
        }
        if let Some(Err(m)) = row.nisn.map(validate_nisn) {
            errors.push(RowError::new(index, "nisn", m));
        }
    }
    let keys = rows.iter().map(|r| {
        let key = r.username.trim().to_lowercase();
        (!key.is_empty()).then_some(key)
    });
    for index in duplicate_indexes(keys) {
        errors.push(RowError::new(index, "username", DUPLICATE_USERNAME_MESSAGE));
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row<'a>(username: &'a str, nisn: Option<&'a str>) -> ImportRow<'a> {
        ImportRow {
            full_name: "Hana Kartika",
            nisn,
            username,
            password: "belajar-rajin7",
        }
    }

    fn fields(errors: &[RowError]) -> Vec<(usize, &'static str)> {
        errors.iter().map(|e| (e.index, e.field)).collect()
    }

    #[test]
    fn row_count_must_be_within_one_and_max() {
        assert!(check_row_count(0, 25).is_err());
        assert!(check_row_count(1, 25).is_ok());
        assert!(check_row_count(25, 25).is_ok());
        assert_eq!(
            check_row_count(26, 25).unwrap_err(),
            "Jumlah baris harus 1–25."
        );
    }

    #[test]
    fn duplicate_indexes_reports_every_row_of_a_repeated_key() {
        let keys = vec![
            Some("a".to_owned()),
            None,
            Some("b".to_owned()),
            Some("a".to_owned()),
            None,
            Some("a".to_owned()),
        ];
        assert_eq!(duplicate_indexes(keys), vec![0, 3, 5]);
        assert!(duplicate_indexes(vec![None, None]).is_empty());
    }

    #[test]
    fn valid_import_rows_pass() {
        let rows = [
            row("hana", Some("0112345671")),
            row("budi", None),
            row("citra", None),
        ];
        assert!(check_import_rows(&rows).is_empty());
    }

    #[test]
    fn import_rows_get_the_single_student_format_rules() {
        let rows = [ImportRow {
            full_name: "  ",
            nisn: Some("123"),
            username: "Hana K",
            password: "pendek",
        }];
        let errors = check_import_rows(&rows);
        assert_eq!(
            fields(&errors),
            vec![
                (0, "full_name"),
                (0, "nisn"),
                (0, "username"),
                (0, "password")
            ]
        );
        assert_eq!(errors[1].message, "NISN harus 10 angka.");
        assert_eq!(errors[3].message, "Password minimal 8 karakter.");
    }

    #[test]
    fn import_flags_both_rows_of_a_repeated_username_or_nisn() {
        let rows = [
            row("nada.handayani", Some("0112345671")),
            row("budi", Some("0112345671")),
            row("Nada.Handayani", None),
        ];
        let errors = check_import_rows(&rows);
        // "Nada.Handayani" also breaks the lowercase rule; the duplicate is
        // still reported for both rows.
        let dup_username: Vec<usize> = errors
            .iter()
            .filter(|e| e.message == DUPLICATE_USERNAME_MESSAGE)
            .map(|e| e.index)
            .collect();
        let dup_nisn: Vec<usize> = errors
            .iter()
            .filter(|e| e.message == DUPLICATE_NISN_MESSAGE)
            .map(|e| e.index)
            .collect();
        assert_eq!(dup_username, vec![0, 2]);
        assert_eq!(dup_nisn, vec![0, 1]);
    }

    #[test]
    fn update_rows_validate_only_what_changes() {
        let rows = [
            UpdateRow {
                username: "hana",
                full_name: None,
                nisn: Some("0112345671"),
            },
            UpdateRow {
                username: " ",
                full_name: Some(""),
                nisn: Some("12"),
            },
        ];
        let errors = check_update_rows(&rows);
        assert_eq!(
            fields(&errors),
            vec![(1, "username"), (1, "full_name"), (1, "nisn")]
        );
    }

    #[test]
    fn update_flags_a_username_listed_twice() {
        let rows = [
            UpdateRow {
                username: "hana",
                full_name: None,
                nisn: None,
            },
            UpdateRow {
                username: " HANA ",
                full_name: None,
                nisn: None,
            },
        ];
        let errors = check_update_rows(&rows);
        assert_eq!(fields(&errors), vec![(0, "username"), (1, "username")]);
        assert_eq!(errors[0].message, DUPLICATE_USERNAME_MESSAGE);
    }
}
