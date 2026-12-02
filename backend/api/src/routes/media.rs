//! `POST /uploads/images` (FR-14) and `GET /images/{key}` (signed, TRD 7).

use axum::{
    Json, Router,
    body::Body,
    extract::{Multipart, Path, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};

use crate::{
    auth::{RequireRole, Teacher},
    error::{ApiError, ErrorBody},
    routes::admin::school_profile::{ImageUploadForm, read_file_field},
    services,
    state::AppState,
};

/// Hasil pipeline kompresi (`docs/TRD.md` 6.9); file asli tidak disimpan.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ImageUploadResponse {
    /// Kunci untuk `image_key` soal/opsi, mis. `questions/<sha256>/full.webp`.
    #[schema(example = "questions/3f2a…/full.webp")]
    pub image_key: String,
    /// URL bertanda tangan varian `full` (maks 1600 px), berlaku 15 menit.
    pub url: String,
    /// URL bertanda tangan varian `thumb` (400 px).
    pub thumb_url: String,
    pub width: u32,
    pub height: u32,
    /// Ukuran varian `full` setelah kompresi.
    pub bytes: u32,
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
}

/// Tanda tangan URL gambar.
#[derive(Debug, Clone, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SignedImageQuery {
    /// Unix timestamp kedaluwarsa.
    pub exp: i64,
    /// HMAC-SHA256 base64url atas `key|exp`.
    pub sig: String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/uploads/images", post(upload))
        .route("/images/{*key}", get(signed_image))
}

#[utoipa::path(
    post,
    operation_id = "uploads_images_create",
    path = "/uploads/images",
    tag = "media",
    request_body(content = ImageUploadForm, content_type = "multipart/form-data"),
    responses(
        (status = 201, description = "Gambar dikompres (WebP ≤ 1600 px + thumb 400 px) dan disimpan", body = ImageUploadResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN: hanya guru", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR field `file`: bukan JPG/PNG/WebP, lebih dari 2 MB, atau gambar rusak", body = ErrorBody),
    )
)]
pub async fn upload(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    multipart: Multipart,
) -> Result<(StatusCode, Json<ImageUploadResponse>), ApiError> {
    let bytes = read_file_field(multipart, state.config.image_max_bytes).await?;
    let out = services::media::upload_question_image(&state, user.id, bytes).await?;
    Ok((StatusCode::CREATED, Json(out)))
}

#[utoipa::path(
    get,
    operation_id = "images_signed_get",
    path = "/images/{key}",
    tag = "media",
    params(
        ("key" = String, Path, description = "Kunci gambar soal, mis. `questions/<sha256>/full.webp`"),
        SignedImageQuery,
    ),
    responses(
        (status = 200, description = "Isi gambar WebP; `Cache-Control: private, max-age=900`", content_type = "image/webp"),
        (status = 404, description = "NOT_FOUND: tanda tangan salah/kedaluwarsa atau file tidak ada", body = ErrorBody),
    )
)]
pub async fn signed_image(
    State(state): State<AppState>,
    Path(key): Path<String>,
    Query(q): Query<SignedImageQuery>,
) -> Result<Response, ApiError> {
    let bytes = services::media::signed_image(&state, &key, q.exp, &q.sig).await?;
    Ok((
        [
            (header::CONTENT_TYPE, HeaderValue::from_static("image/webp")),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, max-age=900"),
            ),
        ],
        Body::from(bytes),
    )
        .into_response())
}
