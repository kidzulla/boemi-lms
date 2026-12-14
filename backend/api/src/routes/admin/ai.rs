//! `/admin/ai*` (S16, ADR-20, FR-75–FR-87): the super admin connects one AI
//! provider with the school's own API key and watches usage per teacher.
//!
//! No response type here has a field for the API key: the key only ever
//! travels inward (`docs/TRD.md` 7). Request types deliberately do not derive
//! `Debug`, so a key can never be formatted into a log line.

use axum::{
    Json, Router,
    extract::{Query, State},
    routing::{get, post},
};
use boemi_domain::ai::{Currency, FeatureStatus, MonthlyLevel, Provider, UsagePeriod};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    ai::pricing::PriceSource,
    auth::{RequireRole, SuperAdmin},
    error::{ApiError, ErrorBody},
    services,
    state::AppState,
};

/// Konfigurasi Asisten AI tanpa API key.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AiConfigResponse {
    /// Dihitung server, tidak disimpan (FR-86).
    pub status: FeatureStatus,
    /// `false` bila `AI_SECRET_KEY` kosong di `.env`: uji dan simpan ditolak
    /// `AI_SECRET_KEY_MISSING`.
    pub secret_key_configured: bool,
    /// `null` selama belum dikonfigurasi.
    pub provider: Option<Provider>,
    /// Hanya untuk `custom`.
    #[schema(example = "https://ai.contoh.com/v1")]
    pub base_url: Option<String>,
    pub model: Option<String>,
    /// Key tersamar, mis. `sk-…a1b2`. Isi key tidak pernah dikirim.
    #[schema(example = "sk-…a1b2")]
    pub api_key_hint: Option<String>,
    /// `false` bila key tersimpan tidak bisa dibaca dengan `AI_SECRET_KEY`
    /// server ini (mis. setelah restore ke server lain).
    pub key_readable: bool,
    /// Harga per 1 juta token dari tabel harga rilis, dipakai untuk perkiraan
    /// biaya; `null` = tidak ada informasi harga untuk model ini.
    pub effective_price_input_per_mtok: Option<f64>,
    pub effective_price_output_per_mtok: Option<f64>,
    pub price_currency: Option<Currency>,
    pub price_source: Option<PriceSource>,
    /// 1–50, bawaan 5 (FR-81).
    #[schema(example = 5, minimum = 1, maximum = 50)]
    pub daily_limit: i16,
    /// Paling banyak soal dalam satu permintaan guru: 1–50, bawaan 30.
    #[schema(example = 30, minimum = 1, maximum = 50)]
    pub max_questions_per_request: i16,
    /// Batas token per bulan untuk seluruh sekolah; `null` = tanpa batas (K9).
    pub monthly_token_limit: Option<i64>,
    pub enabled: bool,
    /// Super admin mengizinkan AI membuat gambar soal (S20, ADR-26); bawaan
    /// `false`. Guru tetap memilih sendiri di setiap permintaan.
    pub figures_enabled: bool,
    #[serde(with = "time::serde::rfc3339::option")]
    pub verified_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub consented_at: Option<OffsetDateTime>,
    pub consented_by_name: Option<String>,
    /// Kode tetap penyebab gagal terakhir; isi galat penyedia tidak pernah diteruskan.
    pub last_error_code: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_error_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub updated_at: Option<OffsetDateTime>,
}

/// Uji koneksi. `api_key` kosong = pakai key tersimpan (hanya bila penyedia
/// dan endpoint sama dengan yang tersimpan).
#[derive(Clone, Deserialize, ToSchema)]
pub struct AiTestRequest {
    pub provider: Provider,
    /// Wajib untuk `custom`, harus `https://`.
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    #[schema(format = Password)]
    pub api_key: Option<String>,
    /// Diisi untuk menguji satu model (wajib bila daftar model tidak tersedia).
    #[serde(default)]
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AiTestResponse {
    /// Selalu `true`; kegagalan dijawab `422 AI_CONNECTION_FAILED`.
    pub ok: bool,
    /// `false`: penyedia tidak memberi daftar model, nama model diketik (FR-79).
    pub model_list_available: bool,
    pub models: Option<Vec<String>>,
    /// `true` bila `model` di permintaan lolos panggilan uji.
    pub model_verified: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub tested_at: OffsetDateTime,
}

/// Simpan seluruh konfigurasi (FR-76–FR-82).
#[derive(Clone, Deserialize, ToSchema)]
pub struct SaveAiConfigRequest {
    pub provider: Provider,
    #[serde(default)]
    pub base_url: Option<String>,
    pub model: String,
    /// Tidak dikirim = tetap memakai key tersimpan; diisi = mengganti seluruh key.
    #[serde(default)]
    #[schema(format = Password)]
    pub api_key: Option<String>,
    #[schema(example = 5, minimum = 1, maximum = 50)]
    pub daily_limit: i64,
    /// 1–50. Tidak dikirim = nilai tersimpan dipertahankan (bawaan 30).
    #[serde(default)]
    #[schema(example = 30, minimum = 1, maximum = 50)]
    pub max_questions_per_request: Option<i64>,
    #[serde(default)]
    pub monthly_token_limit: Option<i64>,
    /// Izinkan AI membuat gambar soal (S20). Tidak dikirim = nilai tersimpan
    /// dipertahankan (bawaan `false`).
    #[serde(default)]
    pub figures_enabled: Option<bool>,
    /// Wajib `true` saat penyedia baru atau berganti (FR-82).
    #[serde(default)]
    pub consent: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AiUsageQuery {
    /// `today`, `7d`, `30d` (bawaan), atau `month`.
    pub period: Option<UsagePeriod>,
}

/// Angka pemakaian; biaya dipisah per mata uang dan tidak pernah dijumlah (K6).
#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
pub struct AiUsageCounts {
    pub succeeded: i64,
    pub failed: i64,
    /// Diblokir cek relevansi.
    pub blocked: i64,
    /// Soal dihasilkan.
    pub questions: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    /// Perkiraan biaya dalam USD; `null` bila tidak ada atau harga tidak diketahui.
    pub cost_usd: Option<f64>,
    /// Perkiraan biaya dalam Rupiah (penyedia Custom).
    pub cost_idr: Option<f64>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AiUsageRow {
    pub teacher_id: Uuid,
    pub full_name: String,
    #[serde(flatten)]
    pub counts: AiUsageCounts,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AiUsageResponse {
    pub period: UsagePeriod,
    /// Tanggal lokal sekolah `YYYY-MM-DD` (menurut `REPORT_UTC_OFFSET`), inklusif.
    #[schema(example = "2026-10-30")]
    pub from: String,
    #[schema(example = "2026-11-28")]
    pub to: String,
    pub totals: AiUsageCounts,
    /// Guru yang mengirim permintaan pada periode ini.
    pub teachers: i64,
    /// Urut perkiraan biaya menurun, lalu token.
    pub items: Vec<AiUsageRow>,
    /// Token masuk + keluar bulan kalender berjalan (K9).
    pub month_tokens_used: i64,
    pub monthly_token_limit: Option<i64>,
    /// Persen batas bulanan yang terpakai; `null` tanpa batas.
    pub monthly_percent: Option<i64>,
    /// `warning` mulai 80%, `reached` di 100%.
    pub monthly_level: MonthlyLevel,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/ai", get(show).put(save).delete(remove))
        .route("/admin/ai/test", post(test))
        .route("/admin/ai/enable", post(enable))
        .route("/admin/ai/disable", post(disable))
        .route("/admin/ai/usage", get(usage))
}

#[utoipa::path(
    get,
    operation_id = "admin_ai_show",
    path = "/admin/ai",
    tag = "admin",
    responses(
        (status = 200, description = "Konfigurasi dan status fitur; tanpa API key", body = AiConfigResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN: bukan super admin", body = ErrorBody),
    )
)]
pub async fn show(
    State(state): State<AppState>,
    _user: RequireRole<SuperAdmin>,
) -> Result<Json<AiConfigResponse>, ApiError> {
    Ok(Json(services::ai::get(&state).await?))
}

#[utoipa::path(
    post,
    operation_id = "admin_ai_test",
    path = "/admin/ai/test",
    tag = "admin",
    request_body = AiTestRequest,
    responses(
        (status = 200, description = "Terhubung; daftar model bila penyedia memberinya", body = AiTestResponse),
        (status = 409, description = "AI_SECRET_KEY_MISSING", body = ErrorBody),
        (status = 422, description = "AI_CONNECTION_FAILED dengan `reason`, atau VALIDATION_ERROR per field", body = ErrorBody),
        (status = 429, description = "RATE_LIMITED: 10 uji per menit per super admin", body = ErrorBody),
    )
)]
pub async fn test(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Json(body): Json<AiTestRequest>,
) -> Result<Json<AiTestResponse>, ApiError> {
    Ok(Json(
        services::ai::test_connection(&state, user.id, body).await?,
    ))
}

#[utoipa::path(
    put,
    operation_id = "admin_ai_save",
    path = "/admin/ai",
    tag = "admin",
    request_body = SaveAiConfigRequest,
    responses(
        (status = 200, description = "Tersimpan. Simpan pertama dan simpan setelah ganti penyedia langsung mengaktifkan fitur", body = AiConfigResponse),
        (status = 409, description = "AI_NOT_VERIFIED (belum ada uji koneksi yang cocok) atau AI_SECRET_KEY_MISSING", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR per field, termasuk `consent` saat penyedia berganti", body = ErrorBody),
    )
)]
pub async fn save(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Json(body): Json<SaveAiConfigRequest>,
) -> Result<Json<AiConfigResponse>, ApiError> {
    Ok(Json(services::ai::save(&state, user.id, body).await?))
}

#[utoipa::path(
    post,
    operation_id = "admin_ai_enable",
    path = "/admin/ai/enable",
    tag = "admin",
    responses(
        (status = 200, description = "Fitur aktif lagi tanpa mengisi ulang konfigurasi (FR-83)", body = AiConfigResponse),
        (status = 409, description = "AI_NOT_VERIFIED: belum ada konfigurasi", body = ErrorBody),
    )
)]
pub async fn enable(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
) -> Result<Json<AiConfigResponse>, ApiError> {
    Ok(Json(
        services::ai::set_enabled(&state, user.id, true).await?,
    ))
}

#[utoipa::path(
    post,
    operation_id = "admin_ai_disable",
    path = "/admin/ai/disable",
    tag = "admin",
    responses(
        (status = 200, description = "Fitur nonaktif; konfigurasi tetap tersimpan (FR-83)", body = AiConfigResponse),
        (status = 409, description = "AI_NOT_VERIFIED: belum ada konfigurasi", body = ErrorBody),
    )
)]
pub async fn disable(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
) -> Result<Json<AiConfigResponse>, ApiError> {
    Ok(Json(
        services::ai::set_enabled(&state, user.id, false).await?,
    ))
}

#[utoipa::path(
    delete,
    operation_id = "admin_ai_delete",
    path = "/admin/ai",
    tag = "admin",
    responses(
        (status = 200, description = "Konfigurasi dihapus; catatan pemakaian tetap (FR-87)", body = AiConfigResponse),
    )
)]
pub async fn remove(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
) -> Result<Json<AiConfigResponse>, ApiError> {
    Ok(Json(services::ai::delete(&state, user.id).await?))
}

#[utoipa::path(
    get,
    operation_id = "admin_ai_usage",
    path = "/admin/ai/usage",
    tag = "admin",
    params(AiUsageQuery),
    responses(
        (status = 200, description = "Pemakaian per guru dan total pada periode (FR-84, FR-85)", body = AiUsageResponse),
        (status = 403, description = "FORBIDDEN: bukan super admin", body = ErrorBody),
    )
)]
pub async fn usage(
    State(state): State<AppState>,
    _user: RequireRole<SuperAdmin>,
    Query(query): Query<AiUsageQuery>,
) -> Result<Json<AiUsageResponse>, ApiError> {
    Ok(Json(
        services::ai::usage(&state, query.period.unwrap_or_default()).await?,
    ))
}
