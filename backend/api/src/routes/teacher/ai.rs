//! `GET /teacher/rooms/{id}/ai-status` (S16, FR-88, FR-90): what the question
//! editor needs to decide whether to offer "Buat soal dengan AI". A separate
//! struct without provider, model, or key (`docs/TRD.md` 5).

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::get,
};
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::{RequireRole, Teacher},
    error::{ApiError, ErrorBody},
    services,
    state::AppState,
};

/// Mengapa fitur tidak bisa dipakai sekarang (S18).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AiUnavailableReason {
    /// Belum dikonfigurasi atau dinonaktifkan super admin.
    Disabled,
    /// Status Bermasalah: key, saldo, atau model perlu diperiksa super admin.
    Problem,
    /// Batas token bulanan sekolah tercapai (K9).
    MonthlyLimit,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AiStatusResponse {
    /// `true` hanya bila fitur Aktif dan batas token bulanan sekolah belum tercapai.
    pub available: bool,
    /// Hanya ada saat `available = false`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unavailable_reason: Option<AiUnavailableReason>,
    /// Sisa jatah guru ini hari ini (hari menurut `REPORT_UTC_OFFSET`).
    pub remaining_today: i64,
    pub daily_limit: i16,
    /// Paling banyak soal dalam satu permintaan, diatur super admin (1–50).
    pub max_questions_per_request: i16,
    /// `true` bila super admin mengizinkan gambar soal (S20): form menampilkan
    /// pilihan "Sertakan gambar bila perlu". `false` = `include_figures`
    /// ditolak dengan `422`.
    pub figures_available: bool,
    /// Kapan jatah harian pulih: awal hari berikutnya menurut `REPORT_UTC_OFFSET`.
    #[serde(with = "time::serde::rfc3339")]
    pub quota_resets_at: OffsetDateTime,
    /// Sisa soal yang masih muat di room ini.
    pub room_capacity_left: i64,
    /// Permintaan guru ini yang masih berjalan (S18).
    pub active_generation_id: Option<Uuid>,
    /// Permintaan guru ini di room ini yang drafnya belum disimpan dan masih
    /// bisa ditinjau (K8, sampai 24 jam setelah selesai) (S19).
    pub reviewable_generation_id: Option<Uuid>,
    /// Daftar mapel kurikulum SMP untuk form (PRD AI 6.4).
    pub subjects: Vec<String>,
    /// Saran kelas, hanya bila semua kelas sasaran room jelas satu tingkat.
    pub suggested_grade: Option<i16>,
    /// Saran mapel, hanya bila nama mapel room cocok persis.
    pub suggested_subject: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/teacher/rooms/{id}/ai-status", get(ai_status))
}

#[utoipa::path(
    get,
    operation_id = "teacher_room_ai_status",
    path = "/teacher/rooms/{id}/ai-status",
    tag = "teacher",
    params(("id" = Uuid, Path, description = "Id room")),
    responses(
        (status = 200, description = "Ketersediaan fitur AI untuk room ini; tanpa penyedia, model, atau key", body = AiStatusResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN: bukan guru atau room guru lain", body = ErrorBody),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
    )
)]
pub async fn ai_status(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path(id): Path<Uuid>,
) -> Result<Json<AiStatusResponse>, ApiError> {
    Ok(Json(services::ai::room_status(&state, user.id, id).await?))
}
