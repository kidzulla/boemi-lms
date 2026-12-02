//! `/admin/teachers` (FR-43, FR-45, FR-47, `docs/TRD.md` 6.10).

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
};
use boemi_domain::auth::AccountStatus;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{AccountListQuery, PageMeta};
use crate::{
    auth::{RequireRole, SuperAdmin},
    error::{ApiError, ErrorBody},
    services,
    state::AppState,
};

/// Ringkasan mapel yang diampu untuk kolom "Mengampu".
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TeachingSummary {
    #[schema(example = "Matematika")]
    pub subject_name: String,
    /// Nama kelas yang diampu untuk mapel ini, urut.
    pub class_names: Vec<String>,
}

/// Satu baris tabel guru. Tidak pernah memuat password maupun hash.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TeacherItem {
    pub id: Uuid,
    #[schema(example = "Budi Santoso")]
    pub full_name: String,
    #[schema(example = "budi.santoso")]
    pub username: String,
    pub status: AccountStatus,
    pub teaching: Vec<TeachingSummary>,
    /// Room berstatus Aktif milik guru ini.
    pub active_rooms: i64,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_login_at: Option<OffsetDateTime>,
}

/// Room Aktif guru, ditampilkan di dialog konfirmasi nonaktifkan.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ActiveRoomSummary {
    pub id: Uuid,
    #[schema(example = "UTS IPA Bab 3")]
    pub title: String,
    #[schema(example = "K7M4QX")]
    pub code: String,
    /// Attempt yang sudah dikirim.
    pub submitted: i64,
    /// Siswa aktif di kelas sasaran; `null` bila room tanpa kelas sasaran.
    pub expected: Option<i64>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TeacherDetail {
    #[serde(flatten)]
    pub item: TeacherItem,
    pub active_rooms_detail: Vec<ActiveRoomSummary>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TeacherListResponse {
    pub items: Vec<TeacherItem>,
    pub meta: PageMeta,
    pub count_active: i64,
    pub count_inactive: i64,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateTeacherRequest {
    /// Maks 100 karakter.
    #[schema(example = "Budi Santoso, S.Pd.")]
    pub full_name: String,
    /// 3–32 karakter: huruf kecil, angka, titik, garis bawah, strip; unik (FR-46).
    #[schema(example = "budi.santoso")]
    pub username: String,
    /// Minimal 8 karakter (ADR-12). Tidak pernah dikembalikan server.
    #[schema(example = "kapurtulis-27", format = Password)]
    pub password: String,
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
pub struct UpdateTeacherRequest {
    pub full_name: Option<String>,
    pub username: Option<String>,
}

/// Password baru dari super admin; menghapus semua sesi akun itu.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ResetPasswordRequest {
    #[schema(example = "kapurtulis-27", format = Password)]
    pub password: String,
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
pub struct DeactivateTeacherRequest {
    /// `true` setelah super admin mengonfirmasi dialog; room Aktif guru ditutup lewat `finalize_attempt`.
    #[serde(default)]
    pub close_active_rooms: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct DeactivateTeacherResponse {
    #[serde(flatten)]
    pub teacher: TeacherItem,
    /// Room yang ditutup dalam transaksi yang sama.
    pub closed_rooms: i64,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/teachers", get(list).post(create))
        .route("/admin/teachers/{id}", get(detail).patch(update))
        .route("/admin/teachers/{id}/reset-password", post(reset_password))
        .route("/admin/teachers/{id}/deactivate", post(deactivate))
        .route("/admin/teachers/{id}/activate", post(activate))
}

#[utoipa::path(
    get,
    operation_id = "admin_teachers_list",
    path = "/admin/teachers",
    tag = "admin",
    params(AccountListQuery),
    responses(
        (status = 200, description = "Daftar guru", body = TeacherListResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN", body = ErrorBody),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    _user: RequireRole<SuperAdmin>,
    Query(query): Query<AccountListQuery>,
) -> Result<Json<TeacherListResponse>, ApiError> {
    Ok(Json(services::admin::teachers::list(&state, query).await?))
}

#[utoipa::path(
    post,
    operation_id = "admin_teachers_create",
    path = "/admin/teachers",
    tag = "admin",
    request_body = CreateTeacherRequest,
    responses(
        (status = 201, description = "Akun guru dibuat; password hanya ada di form klien", body = TeacherItem),
        (status = 422, description = "VALIDATION_ERROR per field (username bentrok: \"Username sudah dipakai. Pilih username lain.\") atau WEAK_PASSWORD", body = ErrorBody),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Json(body): Json<CreateTeacherRequest>,
) -> Result<(StatusCode, Json<TeacherItem>), ApiError> {
    let item = services::admin::teachers::create(&state, user.id, body).await?;
    Ok((StatusCode::CREATED, Json(item)))
}

#[utoipa::path(
    get,
    operation_id = "admin_teachers_detail",
    path = "/admin/teachers/{id}",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id guru")),
    responses(
        (status = 200, description = "Detail guru + room Aktif", body = TeacherDetail),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
    )
)]
pub async fn detail(
    State(state): State<AppState>,
    _user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
) -> Result<Json<TeacherDetail>, ApiError> {
    Ok(Json(services::admin::teachers::get(&state, id).await?))
}

#[utoipa::path(
    patch,
    operation_id = "admin_teachers_update",
    path = "/admin/teachers/{id}",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id guru")),
    request_body = UpdateTeacherRequest,
    responses(
        (status = 200, description = "Guru diubah", body = TeacherItem),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR per field", body = ErrorBody),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateTeacherRequest>,
) -> Result<Json<TeacherItem>, ApiError> {
    Ok(Json(
        services::admin::teachers::update(&state, user.id, id, body).await?,
    ))
}

#[utoipa::path(
    post,
    operation_id = "admin_teachers_reset_password",
    path = "/admin/teachers/{id}/reset-password",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id guru")),
    request_body = ResetPasswordRequest,
    responses(
        (status = 204, description = "Password diganti, semua sesi guru dihapus"),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 422, description = "WEAK_PASSWORD", body = ErrorBody),
    )
)]
pub async fn reset_password(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
    Json(body): Json<ResetPasswordRequest>,
) -> Result<StatusCode, ApiError> {
    services::admin::teachers::reset_password(&state, user.id, id, &body.password).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    operation_id = "admin_teachers_deactivate",
    path = "/admin/teachers/{id}/deactivate",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id guru")),
    request_body = DeactivateTeacherRequest,
    responses(
        (status = 200, description = "Guru dinonaktifkan; sesi dihapus; room Aktif ditutup bila diminta", body = DeactivateTeacherResponse),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 409, description = "TEACHER_HAS_ACTIVE_ROOMS (tanpa `close_active_rooms`) atau CANNOT_MODIFY_SELF", body = ErrorBody),
    )
)]
pub async fn deactivate(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
    Json(body): Json<DeactivateTeacherRequest>,
) -> Result<Json<DeactivateTeacherResponse>, ApiError> {
    Ok(Json(
        services::admin::teachers::deactivate(&state, user.id, id, body.close_active_rooms).await?,
    ))
}

#[utoipa::path(
    post,
    operation_id = "admin_teachers_activate",
    path = "/admin/teachers/{id}/activate",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id guru")),
    responses(
        (status = 200, description = "Guru diaktifkan kembali (idempoten)", body = TeacherItem),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
    )
)]
pub async fn activate(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
) -> Result<Json<TeacherItem>, ApiError> {
    Ok(Json(
        services::admin::teachers::activate(&state, user.id, id).await?,
    ))
}
