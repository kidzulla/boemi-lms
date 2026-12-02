//! School branding rules (ADR-10): primary colour format and the WCAG AA
//! contrast check against white text, plus profile field validation.

use crate::error::{DomainError, ErrorCode, FieldError};

pub const SCHOOL_NAME_MAX_CHARS: usize = 200;
pub const WELCOME_TEXT_MAX_CHARS: usize = 280;
pub const NPSN_DIGITS: usize = 8;
pub const MIN_CONTRAST_WITH_WHITE: f64 = 4.5;

/// Parses `#rrggbb` (any case) into bytes.
pub fn parse_hex_color(value: &str) -> Result<[u8; 3], String> {
    let value = value.trim();
    let hex = value
        .strip_prefix('#')
        .filter(|h| h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit()))
        .ok_or_else(|| "Kode hex tidak valid".to_owned())?;
    let channel = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0);
    Ok([channel(0), channel(2), channel(4)])
}

/// `#rrggbb` lower case, the form stored in `school_profile.primary_color`.
pub fn normalize_hex_color(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

fn linear(channel: u8) -> f64 {
    let c = f64::from(channel) / 255.0;
    if c <= 0.039_28 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG 2 relative luminance.
pub fn relative_luminance(rgb: [u8; 3]) -> f64 {
    0.2126 * linear(rgb[0]) + 0.7152 * linear(rgb[1]) + 0.0722 * linear(rgb[2])
}

/// Contrast ratio of white text on this colour (1.0 … 21.0).
pub fn contrast_ratio_with_white(rgb: [u8; 3]) -> f64 {
    (1.0 + 0.05) / (relative_luminance(rgb) + 0.05)
}

/// Returns the normalised colour or `COLOR_CONTRAST_TOO_LOW` /
/// `VALIDATION_ERROR` (`primary_color`).
pub fn validate_primary_color(value: &str) -> Result<String, DomainError> {
    let rgb = parse_hex_color(value)
        .map_err(|m| DomainError::validation(vec![FieldError::new("primary_color", m)]))?;
    if contrast_ratio_with_white(rgb) < MIN_CONTRAST_WITH_WHITE {
        return Err(DomainError::new(ErrorCode::ColorContrastTooLow));
    }
    Ok(normalize_hex_color(rgb))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchoolProfileInput<'a> {
    pub name: &'a str,
    pub npsn: Option<&'a str>,
    pub address: Option<&'a str>,
    pub phone: Option<&'a str>,
    pub email: Option<&'a str>,
    pub headmaster_name: Option<&'a str>,
    pub login_welcome_text: Option<&'a str>,
}

/// Field rules for `PUT /admin/school-profile` (colour is validated apart).
pub fn validate_school_profile(input: &SchoolProfileInput<'_>) -> Result<(), DomainError> {
    let mut fields = Vec::new();
    if let Err(m) = crate::setup::validate_required_text(input.name, SCHOOL_NAME_MAX_CHARS) {
        fields.push(FieldError::new("name", m));
    }
    if let Some(npsn) = present(input.npsn)
        && (npsn.chars().count() != NPSN_DIGITS || !npsn.chars().all(|c| c.is_ascii_digit()))
    {
        fields.push(FieldError::new("npsn", "NPSN harus 8 angka"));
    }
    if let Some(email) = present(input.email)
        && (!email.contains('@') || email.starts_with('@') || email.ends_with('@'))
    {
        fields.push(FieldError::new("email", "Format email tidak valid"));
    }
    for (field, value, max) in [
        ("address", input.address, 500),
        ("phone", input.phone, 30),
        ("headmaster_name", input.headmaster_name, 100),
        (
            "login_welcome_text",
            input.login_welcome_text,
            WELCOME_TEXT_MAX_CHARS,
        ),
    ] {
        if let Some(v) = present(value)
            && v.chars().count() > max
        {
            fields.push(FieldError::new(field, format!("Maksimal {max} karakter")));
        }
    }
    if fields.is_empty() {
        Ok(())
    } else {
        Err(DomainError::validation(fields))
    }
}

/// `Some` only for non-blank input.
pub fn present(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_normalises_hex() {
        assert_eq!(parse_hex_color("#1F5C4A").unwrap(), [0x1f, 0x5c, 0x4a]);
        assert_eq!(normalize_hex_color([0x1f, 0x5c, 0x4a]), "#1f5c4a");
        assert!(parse_hex_color("1f5c4a").is_err());
        assert!(parse_hex_color("#fff").is_err());
        assert!(parse_hex_color("#gggggg").is_err());
    }

    #[test]
    fn contrast_boundaries() {
        assert!((contrast_ratio_with_white([255, 255, 255]) - 1.0).abs() < 1e-9);
        assert!((contrast_ratio_with_white([0, 0, 0]) - 21.0).abs() < 1e-9);
        // #1f5c4a (hijau papan) ≈ 8.3:1, #ffd700 (kuning) ≈ 1.4:1.
        assert!(contrast_ratio_with_white([0x1f, 0x5c, 0x4a]) > 4.5);
        assert!(contrast_ratio_with_white([0xff, 0xd7, 0x00]) < 4.5);
    }

    #[test]
    fn primary_color_rejects_low_contrast() {
        assert_eq!(validate_primary_color("#1F5C4A").unwrap(), "#1f5c4a");
        let err = validate_primary_color("#ffd700").unwrap_err();
        assert_eq!(err.code, ErrorCode::ColorContrastTooLow);
        assert_eq!(
            err.message,
            "Warna ini terlalu terang/gelap untuk dibaca. Pilih warna lain."
        );
        let err = validate_primary_color("blue").unwrap_err();
        assert_eq!(err.code, ErrorCode::ValidationError);
        assert_eq!(err.fields[0].field, "primary_color");
    }

    #[test]
    fn profile_fields() {
        let ok = SchoolProfileInput {
            name: "SMP Nusantara 1",
            npsn: Some("20212345"),
            address: None,
            phone: Some(""),
            email: Some("tu@sekolah.sch.id"),
            headmaster_name: None,
            login_welcome_text: Some("Selamat datang"),
        };
        assert!(validate_school_profile(&ok).is_ok());
        let long = "x".repeat(281);
        let err = validate_school_profile(&SchoolProfileInput {
            name: "",
            npsn: Some("123"),
            email: Some("bukan-email"),
            login_welcome_text: Some(&long),
            ..ok
        })
        .unwrap_err();
        let names: Vec<_> = err.fields.iter().map(|f| f.field.as_str()).collect();
        assert_eq!(names, ["name", "npsn", "email", "login_welcome_text"]);
    }
}
