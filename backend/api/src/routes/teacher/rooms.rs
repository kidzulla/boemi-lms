//! `/teacher/assignments`, `/teacher/rooms*` (FR-01–FR-10, FR-15, FR-39):
//! S3 CRUD + preview, S4 activate / deactivate / close / duplicate.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post, put},
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    CreateRoomRequest, RoomClass, RoomItem, RoomListQuery, RoomListResponse, RoomSubject,
    TeacherAssignmentsResponse, UpdateRoomRequest,
};
use crate::{
    auth::{RequireRole, Teacher},
    error::{ApiError, ErrorBody},
    routes::exam::StudentQuestion,
    services,
    state::AppState,
};

/// Ringkasan room di layar pratinjau (seperti halaman info siswa, FR-18).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PreviewRoom {
    pub id: Uuid,
    pub title: String,
    pub subject: RoomSubject,
    /// Pembukaan untuk siswa; `null` bila tidak diisi.
    pub opening_text: Option<String>,
    /// Kelas sasaran (penanda saja, ADR-06).
    pub target_classes: Vec<RoomClass>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub start_label_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub end_label_at: Option<OffsetDateTime>,
    pub duration_minutes: u32,
    pub question_count: u32,
    pub shuffle_questions: bool,
    pub shuffle_options: bool,
    /// Batas pelanggaran fokus yang tampil di aturan ujian (ADR-19).
    pub max_focus_violations: u32,
}

/// Pratinjau (FR-15): soal dalam urutan tersimpan, DTO siswa tanpa `is_correct`.
/// Pengacakan per siswa baru terjadi saat attempt dimulai (S5).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PreviewResponse {
    pub room: PreviewRoom,
    pub questions: Vec<StudentQuestion>,
}

/// Hasil menutup room (FR-26, FR-30): room Ditutup + jumlah attempt yang
/// dikirim otomatis dengan alasan `room_closed`.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CloseRoomResponse {
    pub room: RoomItem,
    /// Attempt yang masih berjalan dan dikirim otomatis saat ditutup.
    #[schema(example = 3)]
    pub attempts_finalized: u64,
    /// Room besar (`docs/TRD.md` 6.7): sisa attempt yang diselesaikan job latar
    /// beberapa detik kemudian; request siswa ke attempt itu sudah dijawab
    /// `ATTEMPT_SUBMITTED` karena room sudah `closed`. Biasanya 0.
    #[schema(example = 0)]
    pub attempts_pending: u64,
}

/// Naikkan batas pelanggaran fokus saat room Aktif (FR-69, ADR-19).
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct FocusLimitRequest {
    /// 2–10 dan tidak boleh lebih kecil dari batas sekarang.
    #[schema(example = 5, minimum = 2, maximum = 10)]
    pub max_focus_violations: u32,
}

/// Apa yang dilakukan amnesti (FR-71, FR-72).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AmnestyOutcome {
    /// Siswa masih mengerjakan: hitungan pelanggaran kembali 0.
    Reset,
    /// Ujian yang terkirim karena pelanggaran fokus dibuka kembali.
    Reopened,
}

/// Hasil amnesti satu siswa. Tanpa nilai: nilai lama dibatalkan saat ujian
/// dibuka kembali dan dihitung ulang pada pengiriman berikutnya.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AmnestyResponse {
    pub attempt_id: Uuid,
    pub student_id: Uuid,
    pub outcome: AmnestyOutcome,
    /// Hitungan menuju batas setelah amnesti (selalu 0).
    #[schema(example = 0)]
    pub active_violation_count: u32,
    /// Total pelanggaran terhitung sepanjang ujian; tidak pernah direset.
    #[schema(example = 3)]
    pub violation_count: u32,
    /// Berapa kali siswa ini sudah diberi amnesti di room ini.
    #[schema(example = 1)]
    pub amnesty_count: u32,
    /// Batas waktu siswa (jam server); amnesti tidak mengubahnya.
    #[serde(with = "time::serde::rfc3339")]
    pub deadline_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub server_now: OffsetDateTime,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/teacher/assignments", get(assignments))
        .route("/teacher/rooms", get(list).post(create))
        .route("/teacher/rooms/{id}", get(detail).patch(update))
        .route("/teacher/rooms/{id}/preview", get(preview))
        .route("/teacher/rooms/{id}/activate", post(activate))
        .route("/teacher/rooms/{id}/deactivate", post(deactivate))
        .route("/teacher/rooms/{id}/close", post(close))
        .route("/teacher/rooms/{id}/duplicate", post(duplicate))
        .route("/teacher/rooms/{id}/focus-limit", put(raise_focus_limit))
        .route(
            "/teacher/rooms/{id}/attempts/{attempt_id}/amnesty",
            post(grant_amnesty),
        )
}

#[utoipa::path(
    get,
    operation_id = "teacher_assignments",
    path = "/teacher/assignments",
    tag = "teacher",
    responses(
        (status = 200, description = "Mapel dan kelas yang diampu guru ini (aktif saja)", body = TeacherAssignmentsResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN", body = ErrorBody),
    )
)]
pub async fn assignments(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
) -> Result<Json<TeacherAssignmentsResponse>, ApiError> {
    Ok(Json(services::rooms::assignments(&state, user.id).await?))
}

#[utoipa::path(
    get,
    operation_id = "teacher_rooms_list",
    path = "/teacher/rooms",
    tag = "teacher",
    params(RoomListQuery),
    responses(
        (status = 200, description = "Room milik guru ini, terakhir diubah di atas", body = RoomListResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN", body = ErrorBody),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Query(query): Query<RoomListQuery>,
) -> Result<Json<RoomListResponse>, ApiError> {
    Ok(Json(services::rooms::list(&state, user.id, query).await?))
}

#[utoipa::path(
    post,
    operation_id = "teacher_rooms_create",
    path = "/teacher/rooms",
    tag = "teacher",
    request_body = CreateRoomRequest,
    responses(
        (status = 201, description = "Room Draf dibuat dengan Room ID baru", body = RoomItem),
        (status = 422, description = "VALIDATION_ERROR per field (`title`, `subject_id`, `target_class_ids`, `duration_minutes`, `end_label_at`)", body = ErrorBody),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Json(body): Json<CreateRoomRequest>,
) -> Result<(StatusCode, Json<RoomItem>), ApiError> {
    let room = services::rooms::create(&state, user.id, body).await?;
    Ok((StatusCode::CREATED, Json(room)))
}

#[utoipa::path(
    get,
    operation_id = "teacher_rooms_detail",
    path = "/teacher/rooms/{id}",
    tag = "teacher",
    params(("id" = Uuid, Path)),
    responses(
        (status = 200, body = RoomItem),
        (status = 403, description = "FORBIDDEN: room milik guru lain", body = ErrorBody),
        (status = 404, description = "NOT_FOUND: room tidak ada", body = ErrorBody),
    )
)]
pub async fn detail(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path(id): Path<Uuid>,
) -> Result<Json<RoomItem>, ApiError> {
    Ok(Json(services::rooms::get(&state, user.id, id).await?))
}

#[utoipa::path(
    patch,
    operation_id = "teacher_rooms_update",
    path = "/teacher/rooms/{id}",
    tag = "teacher",
    params(("id" = Uuid, Path)),
    request_body = UpdateRoomRequest,
    responses(
        (status = 200, body = RoomItem),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 409, description = "ROOM_LOCKED: pengaturan hanya bisa diubah selama Draf", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR", body = ErrorBody),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateRoomRequest>,
) -> Result<Json<RoomItem>, ApiError> {
    Ok(Json(
        services::rooms::update(&state, user.id, id, body).await?,
    ))
}

#[utoipa::path(
    get,
    operation_id = "teacher_rooms_preview",
    path = "/teacher/rooms/{id}/preview",
    tag = "teacher",
    params(("id" = Uuid, Path)),
    responses(
        (status = 200, description = "Tampilan seperti siswa; tidak pernah memuat `is_correct`", body = PreviewResponse),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
    )
)]
pub async fn preview(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path(id): Path<Uuid>,
) -> Result<Json<PreviewResponse>, ApiError> {
    Ok(Json(services::rooms::preview(&state, user.id, id).await?))
}

#[utoipa::path(
    post,
    operation_id = "teacher_rooms_activate",
    path = "/teacher/rooms/{id}/activate",
    tag = "teacher",
    params(("id" = Uuid, Path)),
    responses(
        (status = 200, description = "Draf → Aktif; `locked_at` terisi saat pertama aktif (FR-05–FR-07)", body = RoomItem),
        (status = 403, description = "FORBIDDEN: room milik guru lain", body = ErrorBody),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 409, description = "ROOM_NOT_READY dengan `problems` (belum ada soal / soal tanpa kunci); ROOM_LOCKED bila status bukan Draf", body = ErrorBody),
    )
)]
pub async fn activate(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path(id): Path<Uuid>,
) -> Result<Json<RoomItem>, ApiError> {
    Ok(Json(services::rooms::activate(&state, user.id, id).await?))
}

#[utoipa::path(
    post,
    operation_id = "teacher_rooms_deactivate",
    path = "/teacher/rooms/{id}/deactivate",
    tag = "teacher",
    params(("id" = Uuid, Path)),
    responses(
        (status = 200, description = "Aktif → Draf, hanya bila belum ada attempt (PRD 8.3); soal tetap terkunci (FR-07)", body = RoomItem),
        (status = 403, description = "FORBIDDEN: room milik guru lain", body = ErrorBody),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 409, description = "ROOM_LOCKED: status bukan Aktif atau sudah ada siswa yang mengerjakan", body = ErrorBody),
    )
)]
pub async fn deactivate(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path(id): Path<Uuid>,
) -> Result<Json<RoomItem>, ApiError> {
    Ok(Json(
        services::rooms::deactivate(&state, user.id, id).await?,
    ))
}

#[utoipa::path(
    post,
    operation_id = "teacher_rooms_close",
    path = "/teacher/rooms/{id}/close",
    tag = "teacher",
    params(("id" = Uuid, Path)),
    responses(
        (status = 200, description = "Aktif → Ditutup; attempt berjalan dikirim otomatis (`room_closed`) lewat `finalize_attempt`", body = CloseRoomResponse),
        (status = 403, description = "FORBIDDEN: room milik guru lain", body = ErrorBody),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 409, description = "ROOM_LOCKED: status bukan Aktif", body = ErrorBody),
    )
)]
pub async fn close(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path(id): Path<Uuid>,
) -> Result<Json<CloseRoomResponse>, ApiError> {
    Ok(Json(services::rooms::close(&state, user.id, id).await?))
}

#[utoipa::path(
    post,
    operation_id = "teacher_rooms_duplicate",
    path = "/teacher/rooms/{id}/duplicate",
    tag = "teacher",
    params(("id" = Uuid, Path)),
    responses(
        (status = 201, description = "Salinan Draf dengan Room ID baru: pengaturan, kelas sasaran, soal, opsi, kunci, dan gambar disalin (FR-10)", body = RoomItem),
        (status = 403, description = "FORBIDDEN: room milik guru lain", body = ErrorBody),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR: mapel/kelas sasaran sumber tidak lagi diampu", body = ErrorBody),
    )
)]
pub async fn duplicate(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<RoomItem>), ApiError> {
    let room = services::rooms::duplicate(&state, user.id, id).await?;
    Ok((StatusCode::CREATED, Json(room)))
}

#[utoipa::path(
    put,
    operation_id = "teacher_rooms_raise_focus_limit",
    path = "/teacher/rooms/{id}/focus-limit",
    tag = "teacher",
    params(("id" = Uuid, Path)),
    request_body = FocusLimitRequest,
    responses(
        (status = 200, description = "Batas pelanggaran fokus dinaikkan; langsung berlaku untuk siswa yang sedang mengerjakan (FR-69)", body = RoomItem),
        (status = 403, description = "FORBIDDEN: room milik guru lain", body = ErrorBody),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 409, description = "ROOM_LOCKED: status bukan Aktif (saat Draf pakai PATCH)", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR field `max_focus_violations`: di luar 2–10 atau lebih kecil dari batas sekarang", body = ErrorBody),
    )
)]
pub async fn raise_focus_limit(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path(id): Path<Uuid>,
    Json(body): Json<FocusLimitRequest>,
) -> Result<Json<RoomItem>, ApiError> {
    Ok(Json(
        services::rooms::raise_focus_limit(&state, user.id, id, body.max_focus_violations).await?,
    ))
}

#[utoipa::path(
    post,
    operation_id = "teacher_rooms_grant_amnesty",
    path = "/teacher/rooms/{id}/attempts/{attempt_id}/amnesty",
    tag = "teacher",
    params(("id" = Uuid, Path, description = "Id room"), ("attempt_id" = Uuid, Path)),
    responses(
        (status = 200, description = "Hitungan pelanggaran kembali 0; attempt yang terkirim karena `focus_violation` dibuka kembali tanpa tambahan waktu (FR-71, FR-72)", body = AmnestyResponse),
        (status = 403, description = "FORBIDDEN: room milik guru lain", body = ErrorBody),
        (status = 404, description = "NOT_FOUND: room tidak ada, atau attempt bukan milik room ini", body = ErrorBody),
        (status = 409, description = "AMNESTY_NOT_ALLOWED: room bukan Aktif, tidak ada pelanggaran aktif, terkirim bukan karena pelanggaran fokus, atau waktu siswa sudah habis", body = ErrorBody),
    )
)]
pub async fn grant_amnesty(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path((id, attempt_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<AmnestyResponse>, ApiError> {
    Ok(Json(
        services::attempts::grant_amnesty(&state, user.id, id, attempt_id).await?,
    ))
}
