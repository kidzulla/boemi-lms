//! `/admin/proctors` (FR-54, ADR-15, `docs/TRD.md` 5 dan 6.10): akun
//! pengawas mengikuti aturan akun guru (ADR-12) tanpa pengampu dan room.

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

use super::{AccountListQuery, PageMeta, teachers::ResetPasswordRequest};
use crate::{
    auth::{RequireRole, SuperAdmin},
    error::{ApiError, ErrorBody},
    services,
    state::AppState,
};

/// Satu baris tabel pengawas. Tidak pernah memuat password maupun hash.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ProctorItem {
    pub id: Uuid,
    #[schema(example = "Rina Kusuma")]
    pub full_name: String,
    #[schema(example = "rina.kusuma")]
    pub username: String,
    pub status: AccountStatus,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_login_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ProctorListResponse {
    pub items: Vec<ProctorItem>,
    pub meta: PageMeta,
    pub count_active: i64,
    pub count_inactive: i64,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateProctorRequest {
    /// Maks 100 karakter.
    #[schema(example = "Rina Kusuma")]
    pub full_name: String,
    /// 3–32 karakter: huruf kecil, angka, titik, garis bawah, strip; unik di semua akun.
    #[schema(example = "rina.kusuma")]
    pub username: String,
    /// Minimal 8 karakter (ADR-12). Tidak pernah dikembalikan server.
    #[schema(example = "kapurtulis-27", format = Password)]
    pub password: String,
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
pub struct UpdateProctorRequest {
    pub full_name: Option<String>,
    pub username: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/proctors", get(list).post(create))
        .route("/admin/proctors/{id}", get(detail).patch(update))
        .route("/admin/proctors/{id}/reset-password", post(reset_password))
        .route("/admin/proctors/{id}/deactivate", post(deactivate))
        .route("/admin/proctors/{id}/activate", post(activate))
}

#[utoipa::path(
    get,
    operation_id = "admin_proctors_list",
    path = "/admin/proctors",
    tag = "admin",
    params(AccountListQuery),
    responses(
        (status = 200, description = "Daftar pengawas", body = ProctorListResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN", body = ErrorBody),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    _user: RequireRole<SuperAdmin>,
    Query(query): Query<AccountListQuery>,
) -> Result<Json<ProctorListResponse>, ApiError> {
    Ok(Json(services::admin::proctors::list(&state, query).await?))
}

#[utoipa::path(
    post,
    operation_id = "admin_proctors_create",
    path = "/admin/proctors",
    tag = "admin",
    request_body = CreateProctorRequest,
    responses(
        (status = 201, description = "Akun pengawas dibuat; password hanya ada di form klien", body = ProctorItem),
        (status = 422, description = "VALIDATION_ERROR per field (username bentrok: \"Username sudah dipakai. Pilih username lain.\") atau WEAK_PASSWORD", body = ErrorBody),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Json(body): Json<CreateProctorRequest>,
) -> Result<(StatusCode, Json<ProctorItem>), ApiError> {
    let item = services::admin::proctors::create(&state, user.id, body).await?;
    Ok((StatusCode::CREATED, Json(item)))
}

#[utoipa::path(
    get,
    operation_id = "admin_proctors_detail",
    path = "/admin/proctors/{id}",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id pengawas")),
    responses(
        (status = 200, description = "Detail pengawas", body = ProctorItem),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
    )
)]
pub async fn detail(
    State(state): State<AppState>,
    _user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
) -> Result<Json<ProctorItem>, ApiError> {
    Ok(Json(services::admin::proctors::get(&state, id).await?))
}

#[utoipa::path(
    patch,
    operation_id = "admin_proctors_update",
    path = "/admin/proctors/{id}",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id pengawas")),
    request_body = UpdateProctorRequest,
    responses(
        (status = 200, description = "Pengawas diubah", body = ProctorItem),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR per field", body = ErrorBody),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateProctorRequest>,
) -> Result<Json<ProctorItem>, ApiError> {
    Ok(Json(
        services::admin::proctors::update(&state, user.id, id, body).await?,
    ))
}

#[utoipa::path(
    post,
    operation_id = "admin_proctors_reset_password",
    path = "/admin/proctors/{id}/reset-password",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id pengawas")),
    request_body = ResetPasswordRequest,
    responses(
        (status = 204, description = "Password diganti, semua sesi pengawas dihapus"),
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
    services::admin::proctors::reset_password(&state, user.id, id, &body.password).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    operation_id = "admin_proctors_deactivate",
    path = "/admin/proctors/{id}/deactivate",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id pengawas")),
    responses(
        (status = 200, description = "Pengawas dinonaktifkan (idempoten); semua sesinya dihapus", body = ProctorItem),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
    )
)]
pub async fn deactivate(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
) -> Result<Json<ProctorItem>, ApiError> {
    Ok(Json(
        services::admin::proctors::deactivate(&state, user.id, id).await?,
    ))
}

#[utoipa::path(
    post,
    operation_id = "admin_proctors_activate",
    path = "/admin/proctors/{id}/activate",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id pengawas")),
    responses(
        (status = 200, description = "Pengawas diaktifkan kembali (idempoten)", body = ProctorItem),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
    )
)]
pub async fn activate(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
) -> Result<Json<ProctorItem>, ApiError> {
    Ok(Json(
        services::admin::proctors::activate(&state, user.id, id).await?,
    ))
}
