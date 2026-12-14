//! `/teacher/rooms/{id}/ai-generations*` (S18, FR-89–FR-95, ADR-22): register
//! a generate request, poll it, confirm a "Sebagian relevan" warning, cancel.
//!
//! The provider is only ever called from a background task, so no handler
//! here waits for it (`docs/TRD.md` 6.14). The polling DTO carries
//! `is_correct` and is returned to the owning teacher only; no student DTO
//! touches a draft.

use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header::LOCATION},
    routing::{get, post},
};
use boemi_domain::ai::generation::{
    DraftOption, GenerateParams, GenerationErrorCode, GenerationStatus, Relevance,
};
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    API_PREFIX,
    auth::{RequireRole, Teacher},
    error::{ApiError, ErrorBody},
    services,
    state::AppState,
};

/// Satu draf soal di layar tinjauan. Hanya untuk guru pemilik room: memuat
/// kunci jawaban. Menjadi soal hanya lewat `questions/batch`.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct GenerationDraft {
    pub body: String,
    /// Tepat satu `is_correct`.
    pub options: Vec<DraftOption>,
    /// Kunci gambar soal (S20): diagram dari AI yang sudah dirasterkan server
    /// menjadi WebP. Kirim apa adanya ke `questions/batch`, atau hilangkan
    /// untuk menyimpan soal tanpa gambar. Tidak ada = draf tanpa gambar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_key: Option<String>,
    /// URL bertanda tangan gambar ukuran penuh; berlaku sampai
    /// `image_urls_expire_at`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_thumb_url: Option<String>,
}

/// Satu permintaan generate. Kegagalan provider, waktu habis, dan topik tidak
/// relevan tampil di sini sebagai `status` + `error_code`, bukan kode HTTP.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct GenerationResponse {
    pub id: Uuid,
    pub status: GenerationStatus,
    /// Parameter yang dikirim guru.
    pub params: GenerateParams,
    /// Hasil cek relevansi; ada sejak cek selesai.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relevance: Option<Relevance>,
    /// Penyebab `failed` atau `cancelled` otomatis.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<GenerationErrorCode>,
    /// Draf yang lolos pemeriksaan server; hanya terisi saat `succeeded`,
    /// belum disimpan, dan belum kedaluwarsa. Teks dari AI: tampilkan sebagai
    /// teks biasa.
    pub drafts: Vec<GenerationDraft>,
    /// Kapan `image_url` pada draf kedaluwarsa (15 menit); hanya ada bila
    /// ada draf bergambar. Ambil ulang resource ini untuk URL baru.
    #[serde(
        skip_serializing_if = "Option::is_none",
        with = "time::serde::rfc3339::option"
    )]
    pub image_urls_expire_at: Option<OffsetDateTime>,
    /// Jumlah soal yang diminta.
    pub requested_count: u32,
    /// Jumlah draf yang lolos pemeriksaan.
    pub produced_count: u32,
    /// Jumlah soal dari AI yang dibuang karena formatnya tidak lengkap (FR-94).
    pub discarded_count: u32,
    /// Jumlah soal yang sudah disimpan ke room dari permintaan ini.
    pub saved_count: u32,
    /// Kapan draf dikosongkan (24 jam setelah selesai, K8); hanya saat `succeeded`.
    #[serde(
        skip_serializing_if = "Option::is_none",
        with = "time::serde::rfc3339::option"
    )]
    pub drafts_expire_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(
        skip_serializing_if = "Option::is_none",
        with = "time::serde::rfc3339::option"
    )]
    pub finished_at: Option<OffsetDateTime>,
    /// Jeda sebelum polling berikutnya; tidak ada lagi saat status final.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(example = 2000)]
    pub poll_after_ms: Option<u32>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/teacher/rooms/{id}/ai-generations", post(create))
        .route("/teacher/rooms/{id}/ai-generations/{gid}", get(show))
        .route(
            "/teacher/rooms/{id}/ai-generations/{gid}/confirm",
            post(confirm),
        )
        .route(
            "/teacher/rooms/{id}/ai-generations/{gid}/cancel",
            post(cancel),
        )
        .route(
            "/teacher/rooms/{id}/ai-generations/{gid}/discard",
            post(discard),
        )
}

#[utoipa::path(
    post,
    operation_id = "teacher_ai_generations_discard",
    path = "/teacher/rooms/{id}/ai-generations/{gid}/discard",
    tag = "teacher",
    params(("id" = Uuid, Path, description = "Id room"), ("gid" = Uuid, Path, description = "Id permintaan")),
    responses(
        (status = 200, description = "Draf yang belum disimpan dibuang sekarang (tanpa menunggu 24 jam); jatah tetap terpakai. Idempoten: permintaan tanpa draf dijawab apa adanya", body = GenerationResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN", body = ErrorBody),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
    )
)]
pub async fn discard(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path((id, gid)): Path<(Uuid, Uuid)>,
) -> Result<Json<GenerationResponse>, ApiError> {
    Ok(Json(
        services::ai_generation::discard(&state, user.id, id, gid).await?,
    ))
}

#[utoipa::path(
    post,
    operation_id = "teacher_ai_generations_create",
    path = "/teacher/rooms/{id}/ai-generations",
    tag = "teacher",
    params(("id" = Uuid, Path, description = "Id room")),
    request_body = GenerateParams,
    responses(
        (status = 202, description = "Permintaan terdaftar dan berjalan di latar; polling ke `Location`", body = GenerationResponse,
            headers(("Location" = String, description = "Alamat resource polling"))),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN: bukan guru atau room guru lain", body = ErrorBody),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 409, description = "ROOM_LOCKED, AI_DISABLED, atau AI_GENERATE_IN_PROGRESS (body memuat `generation_id`)", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR: `grade`, `subject`, `topic`, `option_count`, `question_count`, atau `include_figures` (gambar belum diizinkan super admin)", body = ErrorBody),
        (status = 429, description = "AI_DAILY_LIMIT_REACHED atau AI_MONTHLY_LIMIT_REACHED (body memuat `resets_at`)", body = ErrorBody),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path(id): Path<Uuid>,
    Json(body): Json<GenerateParams>,
) -> Result<(StatusCode, HeaderMap, Json<GenerationResponse>), ApiError> {
    let generation = services::ai_generation::create(&state, user.id, id, body).await?;
    let mut headers = HeaderMap::new();
    let location = format!(
        "{API_PREFIX}/teacher/rooms/{id}/ai-generations/{}",
        generation.id
    );
    if let Ok(value) = HeaderValue::from_str(&location) {
        headers.insert(LOCATION, value);
    }
    Ok((StatusCode::ACCEPTED, headers, Json(generation)))
}

#[utoipa::path(
    get,
    operation_id = "teacher_ai_generations_show",
    path = "/teacher/rooms/{id}/ai-generations/{gid}",
    tag = "teacher",
    params(("id" = Uuid, Path, description = "Id room"), ("gid" = Uuid, Path, description = "Id permintaan")),
    responses(
        (status = 200, description = "Status permintaan; draf memuat kunci jawaban dan hanya untuk guru pemilik room", body = GenerationResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN: bukan guru atau room guru lain", body = ErrorBody),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
    )
)]
pub async fn show(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path((id, gid)): Path<(Uuid, Uuid)>,
) -> Result<Json<GenerationResponse>, ApiError> {
    Ok(Json(
        services::ai_generation::get(&state, user.id, id, gid).await?,
    ))
}

#[utoipa::path(
    post,
    operation_id = "teacher_ai_generations_confirm",
    path = "/teacher/rooms/{id}/ai-generations/{gid}/confirm",
    tag = "teacher",
    params(("id" = Uuid, Path, description = "Id room"), ("gid" = Uuid, Path, description = "Id permintaan")),
    responses(
        (status = 200, description = "Lanjut membuat soal setelah Sebagian relevan. Idempoten: permintaan yang statusnya sudah berpindah dijawab apa adanya", body = GenerationResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN", body = ErrorBody),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
    )
)]
pub async fn confirm(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path((id, gid)): Path<(Uuid, Uuid)>,
) -> Result<Json<GenerationResponse>, ApiError> {
    Ok(Json(
        services::ai_generation::confirm(&state, user.id, id, gid).await?,
    ))
}

#[utoipa::path(
    post,
    operation_id = "teacher_ai_generations_cancel",
    path = "/teacher/rooms/{id}/ai-generations/{gid}/cancel",
    tag = "teacher",
    params(("id" = Uuid, Path, description = "Id room"), ("gid" = Uuid, Path, description = "Id permintaan")),
    responses(
        (status = 200, description = "Dibatalkan; jatah harian tidak berkurang. Idempoten: permintaan yang sudah final dijawab apa adanya", body = GenerationResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN", body = ErrorBody),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
    )
)]
pub async fn cancel(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path((id, gid)): Path<(Uuid, Uuid)>,
) -> Result<Json<GenerationResponse>, ApiError> {
    Ok(Json(
        services::ai_generation::cancel(&state, user.id, id, gid).await?,
    ))
}
