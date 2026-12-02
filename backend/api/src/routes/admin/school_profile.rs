//! `/admin/school-profile` (ADR-10, FR-49): profil + tampilan sekolah,
//! upload logo dan latar login lewat pipeline kompresi (`docs/TRD.md` 6.9).

use axum::{
    Json, Router,
    extract::{Multipart, State},
    routing::{get, put},
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::{
    auth::{RequireRole, SuperAdmin},
    error::{ApiError, ErrorBody},
    services::{self, admin::school_profile::BrandingImageKind},
    state::AppState,
};

/// Profil dan tampilan sekolah seperti tersimpan.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SchoolProfileResponse {
    #[schema(example = "SMP Nusantara 1")]
    pub name: String,
    #[schema(example = "20212345")]
    pub npsn: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub headmaster_name: Option<String>,
    /// `#rrggbb` huruf kecil; lolos kontras 4,5:1 terhadap teks putih.
    #[schema(example = "#1f5c4a")]
    pub primary_color: String,
    /// Maks 280 karakter.
    pub login_welcome_text: Option<String>,
    /// URL publik logo 512 px (WebP); `null` bila belum ada logo (UI menampilkan inisial).
    pub logo_url: Option<String>,
    /// Favicon 32 px PNG dibuat otomatis dari logo.
    pub favicon_url: Option<String>,
    /// Latar halaman login maks 1920 px (WebP).
    pub login_bg_url: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

/// `PUT` mengganti seluruh field teks; logo dan latar lewat endpoint sendiri.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct UpdateSchoolProfileRequest {
    /// Wajib, maks 200 karakter.
    #[schema(example = "SMP Nusantara 1")]
    pub name: String,
    /// 8 digit angka bila diisi.
    pub npsn: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub headmaster_name: Option<String>,
    /// `#rrggbb`; ditolak `COLOR_CONTRAST_TOO_LOW` bila teks putih di atasnya < 4,5:1.
    #[schema(example = "#1f5c4a")]
    pub primary_color: String,
    /// Maks 280 karakter.
    pub login_welcome_text: Option<String>,
}

/// Form multipart dengan satu field `file` (JPG/PNG/WebP, maks `IMAGE_MAX_BYTES`).
#[derive(Debug, ToSchema)]
#[allow(dead_code)]
pub struct ImageUploadForm {
    #[schema(value_type = String, format = Binary)]
    pub file: Vec<u8>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/school-profile", get(show).put(update))
        .route(
            "/admin/school-profile/logo",
            put(upload_logo).delete(delete_logo),
        )
        .route(
            "/admin/school-profile/login-background",
            put(upload_login_bg).delete(delete_login_bg),
        )
}

#[utoipa::path(
    get,
    operation_id = "admin_school_profile_show",
    path = "/admin/school-profile",
    tag = "admin",
    responses(
        (status = 200, description = "Profil dan tampilan sekolah", body = SchoolProfileResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN", body = ErrorBody),
    )
)]
pub async fn show(
    State(state): State<AppState>,
    _user: RequireRole<SuperAdmin>,
) -> Result<Json<SchoolProfileResponse>, ApiError> {
    Ok(Json(services::admin::school_profile::get(&state).await?))
}

#[utoipa::path(
    put,
    operation_id = "admin_school_profile_update",
    path = "/admin/school-profile",
    tag = "admin",
    request_body = UpdateSchoolProfileRequest,
    responses(
        (status = 200, description = "Tersimpan; GET /public/branding langsung berubah", body = SchoolProfileResponse),
        (status = 422, description = "VALIDATION_ERROR per field atau COLOR_CONTRAST_TOO_LOW", body = ErrorBody),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Json(body): Json<UpdateSchoolProfileRequest>,
) -> Result<Json<SchoolProfileResponse>, ApiError> {
    Ok(Json(
        services::admin::school_profile::update(&state, user.id, body).await?,
    ))
}

#[utoipa::path(
    put,
    operation_id = "admin_school_profile_upload_logo",
    path = "/admin/school-profile/logo",
    tag = "admin",
    request_body(content = ImageUploadForm, content_type = "multipart/form-data"),
    responses(
        (status = 200, description = "Logo diganti: WebP 512 px + favicon 32/192 px; file asli tidak disimpan", body = SchoolProfileResponse),
        (status = 422, description = "VALIDATION_ERROR field `file`: format bukan JPG/PNG/WebP, lebih dari 2 MB, atau gambar rusak", body = ErrorBody),
    )
)]
pub async fn upload_logo(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    multipart: Multipart,
) -> Result<Json<SchoolProfileResponse>, ApiError> {
    let bytes = read_file_field(multipart, state.config.image_max_bytes).await?;
    Ok(Json(
        services::admin::school_profile::set_image(&state, user.id, BrandingImageKind::Logo, bytes)
            .await?,
    ))
}

#[utoipa::path(
    delete,
    operation_id = "admin_school_profile_delete_logo",
    path = "/admin/school-profile/logo",
    tag = "admin",
    responses((status = 200, description = "Logo dihapus; UI kembali ke inisial", body = SchoolProfileResponse))
)]
pub async fn delete_logo(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
) -> Result<Json<SchoolProfileResponse>, ApiError> {
    Ok(Json(
        services::admin::school_profile::clear_image(&state, user.id, BrandingImageKind::Logo)
            .await?,
    ))
}

#[utoipa::path(
    put,
    operation_id = "admin_school_profile_upload_login_bg",
    path = "/admin/school-profile/login-background",
    tag = "admin",
    request_body(content = ImageUploadForm, content_type = "multipart/form-data"),
    responses(
        (status = 200, description = "Latar login diganti: WebP maks 1920 px", body = SchoolProfileResponse),
        (status = 422, description = "VALIDATION_ERROR field `file`", body = ErrorBody),
    )
)]
pub async fn upload_login_bg(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    multipart: Multipart,
) -> Result<Json<SchoolProfileResponse>, ApiError> {
    let bytes = read_file_field(multipart, state.config.image_max_bytes).await?;
    Ok(Json(
        services::admin::school_profile::set_image(
            &state,
            user.id,
            BrandingImageKind::LoginBackground,
            bytes,
        )
        .await?,
    ))
}

#[utoipa::path(
    delete,
    operation_id = "admin_school_profile_delete_login_bg",
    path = "/admin/school-profile/login-background",
    tag = "admin",
    responses((status = 200, description = "Latar login dihapus", body = SchoolProfileResponse))
)]
pub async fn delete_login_bg(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
) -> Result<Json<SchoolProfileResponse>, ApiError> {
    Ok(Json(
        services::admin::school_profile::clear_image(
            &state,
            user.id,
            BrandingImageKind::LoginBackground,
        )
        .await?,
    ))
}

/// Reads the single `file` part, enforcing the byte limit while streaming so
/// an oversized upload never sits fully in memory.
pub(crate) async fn read_file_field(
    mut multipart: Multipart,
    max_bytes: u64,
) -> Result<Vec<u8>, ApiError> {
    let too_large = || ApiError::field("file", format!("Maksimal {} MB", max_bytes / 1_048_576));
    while let Some(mut field) = multipart.next_field().await.map_err(|e| {
        // Axum's default body limit (2 MB) trips before our own counter does.
        if e.status() == axum::http::StatusCode::PAYLOAD_TOO_LARGE {
            too_large()
        } else {
            ApiError::field("file", "Unggahan tidak valid")
        }
    })? {
        if field.name() != Some("file") {
            continue;
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = field.chunk().await.map_err(|e| {
            if e.status() == axum::http::StatusCode::PAYLOAD_TOO_LARGE {
                too_large()
            } else {
                ApiError::field("file", "Unggahan terputus")
            }
        })? {
            if (bytes.len() + chunk.len()) as u64 > max_bytes {
                return Err(too_large());
            }
            bytes.extend_from_slice(&chunk);
        }
        return Ok(bytes);
    }
    Err(ApiError::field("file", "Pilih satu file gambar"))
}
