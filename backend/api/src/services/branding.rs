//! Public branding (ADR-10): the response every screen loads, its ETag, and
//! the branding images served from the `ImageStore`.

use boemi_domain::ErrorCode;
use boemi_infra::{ImageStore, repos::school_profile};
use sha2::{Digest, Sha256};

use crate::{
    error::ApiError,
    routes::{branding::BrandingResponse, teacher::letterhead::SchoolLetterheadResponse},
    state::AppState,
};

/// Same placeholder as `--color-primary-600` in `tokens.css` and the column
/// default in `0001_init.sql`; used only before setup has run.
pub const DEFAULT_PRIMARY_COLOR: &str = "#1f55d1";

/// Only keys below this prefix are public; question images get signed URLs
/// in a later slice (`docs/TRD.md` 7).
pub const PUBLIC_PREFIX: &str = "branding/";

pub struct PublicImage {
    pub bytes: Vec<u8>,
    pub content_type: &'static str,
}

/// Public URL of a stored branding image (served by `GET /public/images/{key}`).
pub fn image_url(key: &str) -> String {
    format!("{}/public/images/{key}", crate::API_PREFIX)
}

/// `branding/<sha>/logo.webp` → `branding/<sha>/favicon-<size>.png`.
pub fn favicon_key(logo_key: &str, size: u32) -> String {
    match logo_key.rsplit_once('/') {
        Some((dir, _)) => format!("{dir}/favicon-{size}.png"),
        None => format!("favicon-{size}.png"),
    }
}

pub async fn current(state: &AppState) -> Result<BrandingResponse, ApiError> {
    let profile = school_profile::find(&state.pool).await?;
    Ok(match profile {
        Some(p) => BrandingResponse {
            name: p.name,
            logo_url: p.logo_key.as_deref().map(image_url),
            favicon_url: p
                .logo_key
                .as_deref()
                .map(|k| image_url(&favicon_key(k, 32))),
            primary_color: p.primary_color,
            login_bg_url: p.login_bg_key.as_deref().map(image_url),
            login_welcome_text: p.login_welcome_text,
            app_version: state.config.app_version.clone(),
        },
        None => BrandingResponse {
            name: String::new(),
            logo_url: None,
            favicon_url: None,
            primary_color: DEFAULT_PRIMARY_COLOR.to_owned(),
            login_bg_url: None,
            login_welcome_text: None,
            app_version: state.config.app_version.clone(),
        },
    })
}

/// Letterhead for the exported question sheet (S21, `docs/TRD.md` 6.17):
/// only what is printed on the sheet, never e-mail or headmaster.
pub async fn letterhead(state: &AppState) -> Result<SchoolLetterheadResponse, ApiError> {
    let profile = school_profile::find(&state.pool).await?;
    Ok(match profile {
        Some(p) => SchoolLetterheadResponse {
            name: p.name,
            npsn: p.npsn,
            address: p.address,
            phone: p.phone,
            logo_url: p.logo_key.as_deref().map(image_url),
        },
        None => SchoolLetterheadResponse {
            name: String::new(),
            npsn: None,
            address: None,
            phone: None,
            logo_url: None,
        },
    })
}

/// Strong ETag from the serialised body, so clients revalidate for free.
pub fn etag(body: &BrandingResponse) -> String {
    let json = serde_json::to_vec(body).unwrap_or_default();
    let digest = Sha256::digest(&json);
    let hex: String = digest.iter().take(16).map(|b| format!("{b:02x}")).collect();
    format!("\"{hex}\"")
}

pub async fn public_image(state: &AppState, key: &str) -> Result<PublicImage, ApiError> {
    let content_type = match key.rsplit_once('.').map(|(_, ext)| ext) {
        Some("webp") => "image/webp",
        Some("png") => "image/png",
        _ => return Err(ApiError::new(ErrorCode::NotFound)),
    };
    if !key.starts_with(PUBLIC_PREFIX) || key.contains("..") {
        return Err(ApiError::new(ErrorCode::NotFound));
    }
    let bytes = state.images.get(key).await?;
    Ok(PublicImage {
        bytes,
        content_type,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn favicon_key_sits_next_to_logo() {
        assert_eq!(
            favicon_key("branding/abc/logo.webp", 32),
            "branding/abc/favicon-32.png"
        );
    }

    #[test]
    fn etag_is_quoted_and_stable() {
        let body = BrandingResponse {
            name: "SMP".into(),
            logo_url: None,
            favicon_url: None,
            primary_color: "#1f5c4a".into(),
            login_bg_url: None,
            login_welcome_text: None,
            app_version: "1".into(),
        };
        let a = etag(&body);
        assert!(a.starts_with('"') && a.ends_with('"'));
        assert_eq!(a, etag(&body));
    }
}
