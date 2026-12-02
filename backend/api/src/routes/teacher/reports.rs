//! `/teacher/rooms/{id}/progress`, `/results`, `/results.xlsx` (S8; FR-32–FR-35,
//! FR-40). Ownership is checked in `services::reports`: another teacher's
//! room is `403 FORBIDDEN`, a missing one `404 NOT_FOUND`.

use axum::{
    Json, Router,
    extract::{Path, State},
    response::Response,
    routing::get,
};
use boemi_domain::{grading::SubmitReason, reports::ParticipantStatus, rooms::RoomStatus};
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::RoomClass;
use crate::{
    auth::{RequireRole, Teacher},
    error::{ApiError, ErrorBody},
    services,
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/teacher/rooms/{id}/progress", get(progress))
        .route("/teacher/rooms/{id}/results", get(results))
        .route("/teacher/rooms/{id}/results.xlsx", get(results_xlsx))
}

/// Jumlah peserta per status (FR-40).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ProgressCounts {
    /// Siswa aktif di kelas sasaran ∪ siswa yang punya attempt (ADR-06).
    pub participants: i64,
    pub not_started: i64,
    pub in_progress: i64,
    pub submitted: i64,
}

/// Satu peserta di tab Progres. Tanpa nilai: nilai ada di `/results`.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ProgressRow {
    pub student_id: Uuid,
    #[schema(example = "Ani Lestari")]
    pub full_name: String,
    #[schema(example = "0012345678")]
    pub nisn: Option<String>,
    /// Kelas saat mengerjakan (`class_id_snapshot`), atau kelas saat ini bila
    /// belum mulai.
    pub class: Option<RoomClass>,
    /// `false` untuk siswa dari luar kelas sasaran (tetap tercatat, ADR-06).
    pub in_target_class: bool,
    pub status: ParticipantStatus,
    #[serde(with = "time::serde::rfc3339::option")]
    pub started_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub deadline_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub submitted_at: Option<OffsetDateTime>,
    /// Sisa waktu menurut jam server; hanya untuk `in_progress`.
    #[schema(example = 1260)]
    pub remaining_seconds: Option<i64>,
    pub submit_reason: Option<SubmitReason>,
    /// Total pelanggaran mode fokus yang dihitung (`tab_hidden`,
    /// `window_blur`) sepanjang ujian; tidak direset amnesti.
    pub violation_count: i32,
    /// Catatan menutup/memuat ulang halaman (`page_closed`); bukan pelanggaran.
    pub page_closed_count: i64,
    /// Id attempt untuk aksi Amnesti; `null` bila belum mulai.
    pub attempt_id: Option<Uuid>,
    /// Hitungan menuju batas room = total dikurangi yang sudah diamnesti.
    #[schema(example = 1)]
    pub active_violation_count: u32,
    /// Berapa kali siswa ini diberi amnesti (FR-73).
    #[schema(example = 0)]
    pub amnesty_count: u32,
    /// Tombol Amnesti boleh tampil: room Aktif, waktu siswa belum habis, dan
    /// siswa sedang mengerjakan dengan pelanggaran aktif atau ujiannya
    /// terkirim karena pelanggaran fokus (FR-71, FR-72).
    pub can_amnesty: bool,
}

/// Tab Progres (FR-40), dipolling klien tiap 30 detik.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RoomProgressResponse {
    pub room_id: Uuid,
    pub room_status: RoomStatus,
    #[serde(with = "time::serde::rfc3339")]
    pub server_now: OffsetDateTime,
    /// Batas pelanggaran fokus room saat ini (ADR-19).
    #[schema(example = 2)]
    pub max_focus_violations: u32,
    pub counts: ProgressCounts,
    pub items: Vec<ProgressRow>,
}

/// Ringkasan nilai (FR-32) dari attempt yang sudah terkirim.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ResultsSummary {
    pub participants: i64,
    /// Siswa yang jawabannya sudah terkirim ("mengerjakan").
    pub submitted: i64,
    /// Rata-rata 0–100, satu desimal; `null` bila belum ada yang mengirim.
    #[schema(example = 78.5)]
    pub average_score: Option<f64>,
    pub highest_score: Option<i32>,
    pub lowest_score: Option<i32>,
}

/// Satu baris tabel nilai (FR-33).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ResultRow {
    pub student_id: Uuid,
    pub full_name: String,
    pub nisn: Option<String>,
    pub class: Option<RoomClass>,
    pub in_target_class: bool,
    pub status: ParticipantStatus,
    /// Hanya untuk `submitted`.
    pub score: Option<i32>,
    pub correct_count: Option<i32>,
    pub total_questions: Option<i32>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub started_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub submitted_at: Option<OffsetDateTime>,
    pub submit_reason: Option<SubmitReason>,
    /// Total pelanggaran terhitung; tidak direset amnesti.
    pub violation_count: i32,
    pub page_closed_count: i64,
    /// Hitungan menuju batas room setelah amnesti.
    pub active_violation_count: u32,
    /// Berapa kali siswa ini diberi amnesti (FR-73).
    pub amnesty_count: u32,
}

/// Rekap nilai (FR-32–FR-34): room Aktif (pemantauan) dan Ditutup.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RoomResultsResponse {
    pub room_id: Uuid,
    pub room_status: RoomStatus,
    pub question_count: u32,
    /// Batas pelanggaran fokus room (ADR-19).
    pub max_focus_violations: u32,
    pub summary: ResultsSummary,
    pub items: Vec<ResultRow>,
}

#[utoipa::path(
    get,
    operation_id = "teacher_rooms_progress",
    path = "/teacher/rooms/{id}/progress",
    tag = "teacher",
    params(("id" = Uuid, Path, description = "Id room")),
    responses(
        (status = 200, description = "Status tiap peserta + sisa waktu dari jam server", body = RoomProgressResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN: bukan guru atau room guru lain", body = ErrorBody),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
    )
)]
pub async fn progress(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path(id): Path<Uuid>,
) -> Result<Json<RoomProgressResponse>, ApiError> {
    Ok(Json(
        services::reports::progress(&state, user.id, id).await?,
    ))
}

#[utoipa::path(
    get,
    operation_id = "teacher_rooms_results",
    path = "/teacher/rooms/{id}/results",
    tag = "teacher",
    params(("id" = Uuid, Path, description = "Id room")),
    responses(
        (status = 200, description = "Ringkasan + tabel nilai", body = RoomResultsResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN: bukan guru atau room guru lain", body = ErrorBody),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 409, description = "ROOM_LOCKED: room masih Draf", body = ErrorBody),
    )
)]
pub async fn results(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path(id): Path<Uuid>,
) -> Result<Json<RoomResultsResponse>, ApiError> {
    Ok(Json(services::reports::results(&state, user.id, id).await?))
}

/// Body of the `.xlsx` download, documented as a binary file.
#[derive(ToSchema)]
#[schema(value_type = String, format = Binary)]
pub struct XlsxFile(#[allow(dead_code)] Vec<u8>);

#[utoipa::path(
    get,
    operation_id = "teacher_rooms_results_xlsx",
    path = "/teacher/rooms/{id}/results.xlsx",
    tag = "teacher",
    params(("id" = Uuid, Path, description = "Id room")),
    responses(
        (status = 200, description = "File Excel `.xlsx` satu sheet berisi 10 kolom FR-35", content_type = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", body = XlsxFile),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN: bukan guru atau room guru lain", body = ErrorBody),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 409, description = "ROOM_LOCKED: room masih Draf", body = ErrorBody),
        (status = 429, description = "RATE_LIMITED: unduhan rekap lain sedang berjalan", body = ErrorBody),
    )
)]
pub async fn results_xlsx(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    services::reports::results_xlsx(&state, user.id, id).await
}
