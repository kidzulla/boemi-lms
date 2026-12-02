//! Room settings (FR-01–FR-05, FR-07, ADR-07).

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    error::{DomainError, ErrorCode, FieldError},
    setup::validate_required_text,
};

pub const TITLE_MAX_CHARS: usize = 200;
/// Matches `CHECK (duration_minutes BETWEEN 5 AND 240)` in `0001_init.sql`.
pub const DURATION_MIN: u32 = 5;
pub const DURATION_MAX: u32 = 240;
pub const OPTIONS_MIN: usize = 2;
/// Matches `CHECK (char_length(opening_text) <= 1000)` in `0007_room_opening_text.sql`.
pub const OPENING_TEXT_MAX_CHARS: usize = 1000;
pub const OPENING_TEXT_TOO_LONG: &str = "Maksimal 1.000 karakter";

/// Limits from ADR-07, read from configuration (`ROOM_MAX_QUESTIONS`,
/// `ROOM_MAX_OPTIONS`); the duration range is fixed by the database CHECK.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomLimits {
    pub max_questions: usize,
    pub max_options: usize,
}

impl Default for RoomLimits {
    fn default() -> Self {
        Self {
            max_questions: 100,
            max_options: 5,
        }
    }
}

/// Mirrors the Postgres enum `room_status` (FR-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoomStatus {
    Draft,
    Active,
    Closed,
}

impl RoomStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Active => "active",
            Self::Closed => "closed",
        }
    }
}

impl fmt::Display for RoomStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("status room tidak dikenal: {0}")]
pub struct UnknownRoomStatus(pub String);

impl FromStr for RoomStatus {
    type Err = UnknownRoomStatus;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "draft" => Ok(Self::Draft),
            "active" => Ok(Self::Active),
            "closed" => Ok(Self::Closed),
            other => Err(UnknownRoomStatus(other.to_owned())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomInput<'a> {
    pub title: &'a str,
    pub duration_minutes: u32,
    pub start_label_at: Option<OffsetDateTime>,
    pub end_label_at: Option<OffsetDateTime>,
    pub target_class_ids: &'a [Uuid],
    /// Already normalized with [`normalize_opening_text`].
    pub opening_text: Option<&'a str>,
    /// Focus-violation limit of the room (ADR-19), 2–10.
    pub max_focus_violations: u32,
}

/// Opening text for students ("Pembukaan"): trimmed, and blank means none.
pub fn normalize_opening_text(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
}

/// Field rules only; "subject taught by this teacher" and "target classes
/// taught for that subject" need the database and live in the service.
pub fn validate_room(input: &RoomInput<'_>) -> Result<(), DomainError> {
    let mut fields = Vec::new();
    if let Err(m) = validate_required_text(input.title, TITLE_MAX_CHARS) {
        fields.push(FieldError::new("title", m));
    }
    if !(DURATION_MIN..=DURATION_MAX).contains(&input.duration_minutes) {
        fields.push(FieldError::new(
            "duration_minutes",
            format!("Durasi {DURATION_MIN}–{DURATION_MAX} menit"),
        ));
    }
    if let (Some(start), Some(end)) = (input.start_label_at, input.end_label_at)
        && end <= start
    {
        fields.push(FieldError::new(
            "end_label_at",
            "Waktu tutup harus setelah waktu mulai",
        ));
    }
    if input
        .opening_text
        .is_some_and(|t| t.chars().count() > OPENING_TEXT_MAX_CHARS)
    {
        fields.push(FieldError::new("opening_text", OPENING_TEXT_TOO_LONG));
    }
    if !crate::exam::focus_limit_in_range(input.max_focus_violations) {
        fields.push(FieldError::new(
            "max_focus_violations",
            crate::exam::FOCUS_LIMIT_RANGE_MESSAGE,
        ));
    }
    let mut seen = std::collections::HashSet::new();
    if input.target_class_ids.iter().any(|id| !seen.insert(*id)) {
        fields.push(FieldError::new(
            "target_class_ids",
            "Kelas sasaran tidak boleh ganda",
        ));
    }
    if fields.is_empty() {
        Ok(())
    } else {
        Err(DomainError::validation(fields))
    }
}

/// FR-07: questions are frozen once the room has ever been activated.
pub fn ensure_questions_editable(locked_at: Option<OffsetDateTime>) -> Result<(), DomainError> {
    if locked_at.is_some() {
        return Err(DomainError::new(ErrorCode::RoomLocked));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    fn ok_input<'a>(targets: &'a [Uuid]) -> RoomInput<'a> {
        RoomInput {
            title: "Ulangan Harian 1",
            duration_minutes: 60,
            start_label_at: Some(datetime!(2026-11-20 07:00 UTC)),
            end_label_at: Some(datetime!(2026-11-20 09:00 UTC)),
            target_class_ids: targets,
            opening_text: Some("Baca soal dengan teliti."),
            max_focus_violations: 2,
        }
    }

    #[test]
    fn focus_limit_must_be_two_to_ten() {
        for ok in [2, 5, 10] {
            let input = RoomInput {
                max_focus_violations: ok,
                ..ok_input(&[])
            };
            assert!(validate_room(&input).is_ok(), "{ok}");
        }
        for bad in [0, 1, 11] {
            let input = RoomInput {
                max_focus_violations: bad,
                ..ok_input(&[])
            };
            let err = validate_room(&input).unwrap_err();
            assert_eq!(err.fields[0].field, "max_focus_violations", "{bad}");
        }
    }

    #[test]
    fn valid_room_passes() {
        let targets = [Uuid::now_v7(), Uuid::now_v7()];
        assert!(validate_room(&ok_input(&targets)).is_ok());
        assert!(
            validate_room(&ok_input(&[])).is_ok(),
            "kelas sasaran opsional"
        );
    }

    #[test]
    fn title_and_duration_bounds() {
        let mut input = ok_input(&[]);
        input.title = "  ";
        input.duration_minutes = 4;
        let err = validate_room(&input).unwrap_err();
        assert_eq!(err.code, ErrorCode::ValidationError);
        assert_eq!(err.fields[0].field, "title");
        assert_eq!(err.fields[1].field, "duration_minutes");
        input.title = "Ok";
        input.duration_minutes = 241;
        assert_eq!(
            validate_room(&input).unwrap_err().fields[0].field,
            "duration_minutes"
        );
        input.duration_minutes = 240;
        assert!(validate_room(&input).is_ok());
    }

    #[test]
    fn end_label_must_follow_start_label() {
        let mut input = ok_input(&[]);
        input.end_label_at = input.start_label_at;
        let err = validate_room(&input).unwrap_err();
        assert_eq!(err.fields[0].field, "end_label_at");
        input.end_label_at = None;
        assert!(validate_room(&input).is_ok(), "satu label saja boleh");
    }

    #[test]
    fn opening_text_is_optional_and_limited() {
        let mut input = ok_input(&[]);
        input.opening_text = None;
        assert!(validate_room(&input).is_ok(), "pembukaan opsional");
        let max = "a".repeat(OPENING_TEXT_MAX_CHARS);
        input.opening_text = Some(&max);
        assert!(validate_room(&input).is_ok(), "tepat 1.000 karakter boleh");
        let long = "é".repeat(OPENING_TEXT_MAX_CHARS + 1);
        input.opening_text = Some(&long);
        let err = validate_room(&input).unwrap_err();
        assert_eq!(err.fields[0].field, "opening_text");
        assert_eq!(err.fields[0].message, OPENING_TEXT_TOO_LONG);
    }

    #[test]
    fn opening_text_is_trimmed_and_blank_means_none() {
        assert_eq!(normalize_opening_text(None), None);
        assert_eq!(normalize_opening_text(Some("   \n ")), None);
        assert_eq!(
            normalize_opening_text(Some("  Selamat mengerjakan. ")),
            Some("Selamat mengerjakan.".to_owned())
        );
    }

    #[test]
    fn duplicate_target_classes_rejected() {
        let id = Uuid::now_v7();
        let targets = [id, id];
        let err = validate_room(&ok_input(&targets)).unwrap_err();
        assert_eq!(err.fields[0].field, "target_class_ids");
    }

    #[test]
    fn locked_room_blocks_question_edits() {
        assert!(ensure_questions_editable(None).is_ok());
        let err = ensure_questions_editable(Some(datetime!(2026-11-20 07:00 UTC))).unwrap_err();
        assert_eq!(err.code, ErrorCode::RoomLocked);
        assert_eq!(
            err.message,
            "Soal tidak bisa diubah setelah ujian diaktifkan"
        );
    }

    #[test]
    fn status_round_trips() {
        for s in [RoomStatus::Draft, RoomStatus::Active, RoomStatus::Closed] {
            assert_eq!(s.as_str().parse::<RoomStatus>().unwrap(), s);
        }
        assert!("open".parse::<RoomStatus>().is_err());
    }
}
