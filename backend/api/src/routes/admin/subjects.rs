//! `/admin/subjects` (FR-42, ADR-13).

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{ArchiveListQuery, PageMeta};
use crate::{
    auth::{RequireRole, SuperAdmin},
    error::{ApiError, ErrorBody},
    services,
    state::AppState,
};

/// Satu baris tabel mata pelajaran.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SubjectItem {
    pub id: Uuid,
    #[schema(example = "Matematika")]
    pub name: String,
    #[serde(with = "time::serde::rfc3339::option")]
    pub archived_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    /// Guru berbeda yang mengampu mapel ini.
    pub teachers: i64,
    /// Kelas aktif yang sudah punya pengampu untuk mapel ini.
    pub classes_assigned: i64,
    /// Jumlah kelas aktif di sekolah (pembanding `classes_assigned`).
    pub classes_total: i64,
    /// Room untuk mapel ini.
    pub rooms: i64,
    /// `false` hanya bila belum pernah dirujuk pengampu atau room.
    pub in_use: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SubjectListResponse {
    pub items: Vec<SubjectItem>,
    pub meta: PageMeta,
    pub count_active: i64,
    pub count_archived: i64,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateSubjectRequest {
    /// Nama mapel, maks 100 karakter, unik (tidak peka huruf besar, spasi di ujung dipangkas).
    #[schema(example = "Pendidikan Pancasila")]
    pub name: String,
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
pub struct UpdateSubjectRequest {
    pub name: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/subjects", get(list).post(create))
        .route(
            "/admin/subjects/{id}",
            get(detail).patch(update).delete(delete),
        )
        .route("/admin/subjects/{id}/archive", post(archive))
        .route("/admin/subjects/{id}/restore", post(restore))
}

#[utoipa::path(
    get,
    operation_id = "admin_subjects_list",
    path = "/admin/subjects",
    tag = "admin",
    params(ArchiveListQuery),
    responses(
        (status = 200, description = "Daftar mata pelajaran", body = SubjectListResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN", body = ErrorBody),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    _user: RequireRole<SuperAdmin>,
    Query(query): Query<ArchiveListQuery>,
) -> Result<Json<SubjectListResponse>, ApiError> {
    Ok(Json(services::admin::subjects::list(&state, query).await?))
}

#[utoipa::path(
    post,
    operation_id = "admin_subjects_create",
    path = "/admin/subjects",
    tag = "admin",
    request_body = CreateSubjectRequest,
    responses(
        (status = 201, description = "Mapel dibuat", body = SubjectItem),
        (status = 409, description = "NAME_IN_ARCHIVE: nama sama dengan mapel yang diarsipkan", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR per field (kosong, terlalu panjang, sudah ada)", body = ErrorBody),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Json(body): Json<CreateSubjectRequest>,
) -> Result<(StatusCode, Json<SubjectItem>), ApiError> {
    let item = services::admin::subjects::create(&state, user.id, body).await?;
    Ok((StatusCode::CREATED, Json(item)))
}

#[utoipa::path(
    get,
    operation_id = "admin_subjects_detail",
    path = "/admin/subjects/{id}",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id mapel")),
    responses(
        (status = 200, description = "Detail mapel", body = SubjectItem),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
    )
)]
pub async fn detail(
    State(state): State<AppState>,
    _user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
) -> Result<Json<SubjectItem>, ApiError> {
    Ok(Json(services::admin::subjects::get(&state, id).await?))
}

#[utoipa::path(
    patch,
    operation_id = "admin_subjects_update",
    path = "/admin/subjects/{id}",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id mapel")),
    request_body = UpdateSubjectRequest,
    responses(
        (status = 200, description = "Mapel diubah", body = SubjectItem),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 409, description = "NAME_IN_ARCHIVE", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR per field", body = ErrorBody),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateSubjectRequest>,
) -> Result<Json<SubjectItem>, ApiError> {
    Ok(Json(
        services::admin::subjects::update(&state, user.id, id, body).await?,
    ))
}

#[utoipa::path(
    delete,
    operation_id = "admin_subjects_delete",
    path = "/admin/subjects/{id}",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id mapel")),
    responses(
        (status = 204, description = "Mapel dihapus permanen (hanya bila belum pernah dipakai)"),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 409, description = "IN_USE: sudah dipakai pengampu/room; arsipkan saja (ADR-13)", body = ErrorBody),
    )
)]
pub async fn delete(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    services::admin::subjects::delete(&state, user.id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    operation_id = "admin_subjects_archive",
    path = "/admin/subjects/{id}/archive",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id mapel")),
    responses(
        (status = 200, description = "Mapel diarsipkan (idempoten)", body = SubjectItem),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
    )
)]
pub async fn archive(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
) -> Result<Json<SubjectItem>, ApiError> {
    Ok(Json(
        services::admin::subjects::set_archived(&state, user.id, id, true).await?,
    ))
}

#[utoipa::path(
    post,
    operation_id = "admin_subjects_restore",
    path = "/admin/subjects/{id}/restore",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id mapel")),
    responses(
        (status = 200, description = "Mapel dipulihkan dari arsip (idempoten)", body = SubjectItem),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR: nama sudah dipakai mapel aktif lain", body = ErrorBody),
    )
)]
pub async fn restore(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
) -> Result<Json<SubjectItem>, ApiError> {
    Ok(Json(
        services::admin::subjects::set_archived(&state, user.id, id, false).await?,
    ))
}
