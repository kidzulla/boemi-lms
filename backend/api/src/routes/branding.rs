//! `GET /public/branding` and `GET /public/images/{key}` (ADR-10).

use axum::{
    Json, Router,
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{error::ApiError, services, state::AppState};

/// Identitas sekolah untuk semua layar (`docs/DESIGN_SYSTEM.md` 3).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct BrandingResponse {
    /// Nama sekolah; string kosong sebelum setup selesai.
    #[schema(example = "SMP Nusantara 1")]
    pub name: String,
    /// Logo 512 px (WebP); `null` → tampilkan inisial sekolah.
    pub logo_url: Option<String>,
    /// Favicon 32 px PNG dari logo.
    pub favicon_url: Option<String>,
    /// Warna utama `#rrggbb` huruf kecil.
    #[schema(example = "#1f55d1")]
    pub primary_color: String,
    pub login_bg_url: Option<String>,
    /// Teks sambutan halaman login, maks 280 karakter.
    pub login_welcome_text: Option<String>,
    #[schema(example = "1.0.0")]
    pub app_version: String,
}

/// Cache publik untuk branding (`docs/TRD.md` 5): 5 menit + ETag.
pub const BRANDING_MAX_AGE_SECS: u32 = 300;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/public/branding", get(branding))
        .route("/public/images/{*key}", get(image))
}

#[utoipa::path(
    get,
    operation_id = "public_branding",
    path = "/public/branding",
    tag = "public",
    responses(
        (status = 200, description = "Identitas sekolah; header `ETag` + `Cache-Control: public, max-age=300`", body = BrandingResponse),
        (status = 304, description = "Tidak berubah sejak `If-None-Match`"),
    )
)]
pub async fn branding(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let body = services::branding::current(&state).await?;
    let etag = services::branding::etag(&body);
    let unchanged = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.split(',').any(|t| t.trim() == etag));
    let mut response = if unchanged {
        StatusCode::NOT_MODIFIED.into_response()
    } else {
        Json(body).into_response()
    };
    let headers = response.headers_mut();
    if let Ok(value) = HeaderValue::from_str(&etag) {
        headers.insert(header::ETAG, value);
    }
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=300"),
    );
    Ok(response)
}

#[utoipa::path(
    get,
    operation_id = "public_image",
    path = "/public/images/{key}",
    tag = "public",
    params(("key" = String, Path, description = "Kunci gambar branding, mis. `branding/<sha256>/logo.webp`")),
    responses(
        (status = 200, description = "Isi gambar (image/webp atau image/png); `Cache-Control: public, max-age=31536000, immutable`", content_type = "image/webp"),
        (status = 404, description = "NOT_FOUND: kunci di luar prefiks `branding/` atau file tidak ada", body = crate::error::ErrorBody),
    )
)]
pub async fn image(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Response, ApiError> {
    let image = services::branding::public_image(&state, &key).await?;
    Ok((
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static(image.content_type),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            ),
        ],
        Body::from(image.bytes),
    )
        .into_response())
}
