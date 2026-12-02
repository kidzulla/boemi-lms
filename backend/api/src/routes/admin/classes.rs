//! `/admin/classes` (FR-42, ADR-13).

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

/// Satu baris tabel kelas.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ClassItem {
    pub id: Uuid,
    #[schema(example = "7A")]
    pub name: String,
    #[schema(example = "2026/2027")]
    pub academic_year: String,
    /// Terisi bila diarsipkan (ADR-13).
    #[serde(with = "time::serde::rfc3339::option")]
    pub archived_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    /// Siswa berstatus aktif di kelas ini.
    pub active_students: i64,
    /// Mapel aktif yang sudah punya pengampu untuk kelas ini.
    pub subjects_assigned: i64,
    /// Jumlah mapel aktif di sekolah (pembanding `subjects_assigned`).
    pub subjects_total: i64,
    /// Room yang menjadikan kelas ini kelas sasaran.
    pub rooms: i64,
    /// `false` hanya bila belum pernah dirujuk siswa, pengampu, room, atau attempt; menentukan apakah Hapus ditawarkan.
    pub in_use: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ClassListResponse {
    pub items: Vec<ClassItem>,
    pub meta: PageMeta,
    /// Jumlah kelas aktif dan diarsipkan untuk chip filter.
    pub count_active: i64,
    pub count_archived: i64,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateClassRequest {
    /// Nama kelas, maks 50 karakter, unik per tahun ajaran (tidak peka huruf besar).
    #[schema(example = "7A")]
    pub name: String,
    /// Format `YYYY/YYYY+1`.
    #[schema(example = "2026/2027")]
    pub academic_year: String,
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
pub struct UpdateClassRequest {
    pub name: Option<String>,
    pub academic_year: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/classes", get(list).post(create))
        .route(
            "/admin/classes/{id}",
            get(detail).patch(update).delete(delete),
        )
        .route("/admin/classes/{id}/archive", post(archive))
        .route("/admin/classes/{id}/restore", post(restore))
}

#[utoipa::path(
    get,
    operation_id = "admin_classes_list",
    path = "/admin/classes",
    tag = "admin",
    params(ArchiveListQuery),
    responses(
        (status = 200, description = "Daftar kelas", body = ClassListResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN", body = ErrorBody),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    _user: RequireRole<SuperAdmin>,
    Query(query): Query<ArchiveListQuery>,
) -> Result<Json<ClassListResponse>, ApiError> {
    Ok(Json(services::admin::classes::list(&state, query).await?))
}

#[utoipa::path(
    post,
    operation_id = "admin_classes_create",
    path = "/admin/classes",
    tag = "admin",
    request_body = CreateClassRequest,
    responses(
        (status = 201, description = "Kelas dibuat", body = ClassItem),
        (status = 409, description = "NAME_IN_ARCHIVE: nama sama dengan kelas yang diarsipkan; `archived_id` berisi kelas itu", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR per field (nama kosong/terlalu panjang, tahun ajaran salah, nama sudah ada di tahun ajaran itu)", body = ErrorBody),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Json(body): Json<CreateClassRequest>,
) -> Result<(StatusCode, Json<ClassItem>), ApiError> {
    let item = services::admin::classes::create(&state, user.id, body).await?;
    Ok((StatusCode::CREATED, Json(item)))
}

#[utoipa::path(
    get,
    operation_id = "admin_classes_detail",
    path = "/admin/classes/{id}",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id kelas")),
    responses(
        (status = 200, description = "Detail kelas", body = ClassItem),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
    )
)]
pub async fn detail(
    State(state): State<AppState>,
    _user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
) -> Result<Json<ClassItem>, ApiError> {
    Ok(Json(services::admin::classes::get(&state, id).await?))
}

#[utoipa::path(
    patch,
    operation_id = "admin_classes_update",
    path = "/admin/classes/{id}",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id kelas")),
    request_body = UpdateClassRequest,
    responses(
        (status = 200, description = "Kelas diubah", body = ClassItem),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 409, description = "NAME_IN_ARCHIVE", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR per field", body = ErrorBody),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateClassRequest>,
) -> Result<Json<ClassItem>, ApiError> {
    Ok(Json(
        services::admin::classes::update(&state, user.id, id, body).await?,
    ))
}

#[utoipa::path(
    delete,
    operation_id = "admin_classes_delete",
    path = "/admin/classes/{id}",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id kelas")),
    responses(
        (status = 204, description = "Kelas dihapus permanen (hanya bila belum pernah dipakai)"),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 409, description = "IN_USE: sudah dipakai siswa/pengampu/room/attempt; arsipkan saja (ADR-13)", body = ErrorBody),
    )
)]
pub async fn delete(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    services::admin::classes::delete(&state, user.id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    operation_id = "admin_classes_archive",
    path = "/admin/classes/{id}/archive",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id kelas")),
    responses(
        (status = 200, description = "Kelas diarsipkan (idempoten)", body = ClassItem),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
    )
)]
pub async fn archive(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
) -> Result<Json<ClassItem>, ApiError> {
    Ok(Json(
        services::admin::classes::set_archived(&state, user.id, id, true).await?,
    ))
}

#[utoipa::path(
    post,
    operation_id = "admin_classes_restore",
    path = "/admin/classes/{id}/restore",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id kelas")),
    responses(
        (status = 200, description = "Kelas dipulihkan dari arsip (idempoten)", body = ClassItem),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR: nama sudah dipakai kelas aktif lain", body = ErrorBody),
    )
)]
pub async fn restore(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
) -> Result<Json<ClassItem>, ApiError> {
    Ok(Json(
        services::admin::classes::set_archived(&state, user.id, id, false).await?,
    ))
}
