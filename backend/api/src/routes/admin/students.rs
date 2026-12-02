//! `/admin/students` (FR-44, FR-45, FR-47).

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

use super::{PageMeta, StudentListQuery, teachers::ResetPasswordRequest};
use crate::{
    auth::{RequireRole, SuperAdmin},
    error::{ApiError, ErrorBody},
    services,
    state::AppState,
};

/// Satu baris tabel siswa. Tidak pernah memuat password maupun hash.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct StudentItem {
    pub id: Uuid,
    #[schema(example = "Adinda Putri")]
    pub full_name: String,
    #[schema(example = "adinda.putri")]
    pub username: String,
    /// 10 digit angka; `null` bila NISN belum diketahui.
    #[schema(example = "0112345671")]
    pub nisn: Option<String>,
    pub class_id: Uuid,
    #[schema(example = "7A")]
    pub class_name: String,
    #[schema(example = "2026/2027")]
    pub academic_year: String,
    pub status: AccountStatus,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_login_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct StudentListResponse {
    pub items: Vec<StudentItem>,
    pub meta: PageMeta,
    pub count_active: i64,
    pub count_inactive: i64,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateStudentRequest {
    #[schema(example = "Adinda Putri")]
    pub full_name: String,
    /// Opsional. Bila diisi: tepat 10 digit angka, unik di antara siswa aktif.
    /// Kosong/`null` = belum diketahui, bisa diisi kemudian lewat `PATCH`.
    #[serde(default)]
    #[schema(example = "0112345671")]
    pub nisn: Option<String>,
    /// Kelas aktif.
    pub class_id: Uuid,
    #[schema(example = "adinda.putri")]
    pub username: String,
    /// Minimal 8 karakter (ADR-12). Tidak pernah dikembalikan server.
    #[schema(example = "belajar-rajin7", format = Password)]
    pub password: String,
}

/// Semua field opsional; `class_id` = pindah kelas (riwayat lama tetap memakai `class_id_snapshot`).
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
pub struct UpdateStudentRequest {
    pub full_name: Option<String>,
    /// Tidak dikirim = tetap; string kosong = hapus NISN (belum diketahui).
    pub nisn: Option<String>,
    pub class_id: Option<Uuid>,
    pub username: Option<String>,
}

/// Impor massal (S14): baris sudah lengkap dari klien, termasuk password.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct StudentImportRequest {
    /// `true` = hanya periksa (maks 1.000 baris); `false` = simpan (maks 25 baris).
    #[serde(default)]
    pub dry_run: bool,
    /// Id satu sesi impor dari klien; dicatat di audit setiap siswa.
    pub import_id: Uuid,
    pub items: Vec<CreateStudentRequest>,
}

/// Satu baris pembaruan massal; siswa dicocokkan lewat `username`.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct StudentBulkUpdateItem {
    /// Kunci pencocokan (tidak peka huruf besar); tidak bisa diubah di sini.
    #[schema(example = "adinda.putri")]
    pub username: String,
    /// Tidak dikirim = tetap.
    #[serde(default)]
    pub full_name: Option<String>,
    /// Tidak dikirim = tetap; string kosong = hapus NISN.
    #[serde(default)]
    #[schema(example = "0112345671")]
    pub nisn: Option<String>,
    /// Tidak dikirim = tetap; diisi = pindah ke kelas aktif itu.
    #[serde(default)]
    pub class_id: Option<Uuid>,
}

/// Pembaruan massal (S14): maks 1.000 baris, atomik.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct StudentBulkUpdateRequest {
    /// `true` = hanya periksa; `false` = simpan.
    #[serde(default)]
    pub dry_run: bool,
    /// Id satu sesi pembaruan dari klien; dicatat di audit setiap siswa.
    pub import_id: Uuid,
    pub items: Vec<StudentBulkUpdateItem>,
}

/// Satu masalah pada satu baris `items`.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct BulkRowError {
    /// Posisi baris di `items`, mulai dari 0.
    #[schema(example = 3)]
    pub index: u32,
    #[schema(example = "username")]
    pub field: String,
    #[schema(example = "Username sudah dipakai. Pilih username lain.")]
    pub message: String,
}

/// Hasil impor/pembaruan massal. Tidak pernah memuat password maupun hash.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct StudentBulkResponse {
    pub dry_run: bool,
    /// Jumlah siswa yang dibuat/diubah; selalu 0 pada `dry_run`.
    pub saved: u32,
    /// Id siswa yang dibuat (urutan `items`) atau yang benar-benar berubah.
    pub ids: Vec<Uuid>,
    /// Hanya terisi pada `dry_run`; permintaan simpan yang bermasalah dijawab `422`.
    pub errors: Vec<BulkRowError>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/students", get(list).post(create))
        .route("/admin/students/import", post(import))
        .route("/admin/students/bulk-update", post(bulk_update))
        .route("/admin/students/{id}", get(detail).patch(update))
        .route("/admin/students/{id}/reset-password", post(reset_password))
        .route("/admin/students/{id}/deactivate", post(deactivate))
        .route("/admin/students/{id}/activate", post(activate))
}

#[utoipa::path(
    get,
    operation_id = "admin_students_list",
    path = "/admin/students",
    tag = "admin",
    params(StudentListQuery),
    responses(
        (status = 200, description = "Daftar siswa", body = StudentListResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN", body = ErrorBody),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    _user: RequireRole<SuperAdmin>,
    Query(query): Query<StudentListQuery>,
) -> Result<Json<StudentListResponse>, ApiError> {
    Ok(Json(services::admin::students::list(&state, query).await?))
}

#[utoipa::path(
    post,
    operation_id = "admin_students_create",
    path = "/admin/students",
    tag = "admin",
    request_body = CreateStudentRequest,
    responses(
        (status = 201, description = "Akun siswa dibuat; password hanya ada di form klien", body = StudentItem),
        (status = 422, description = "VALIDATION_ERROR per field (username bentrok, NISN bukan 10 angka, NISN bentrok, kelas tidak aktif) atau WEAK_PASSWORD", body = ErrorBody),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Json(body): Json<CreateStudentRequest>,
) -> Result<(StatusCode, Json<StudentItem>), ApiError> {
    let item = services::admin::students::create(&state, user.id, body).await?;
    Ok((StatusCode::CREATED, Json(item)))
}

#[utoipa::path(
    post,
    operation_id = "admin_students_import",
    path = "/admin/students/import",
    tag = "admin",
    request_body = StudentImportRequest,
    responses(
        (status = 200, description = "Hasil pemeriksaan (`dry_run: true`); tidak ada yang disimpan", body = StudentBulkResponse),
        (status = 201, description = "Semua baris disimpan dalam satu transaksi", body = StudentBulkResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR: field `items` (jumlah baris) atau `items[<index>].<field>`; tidak ada baris yang disimpan", body = ErrorBody),
    )
)]
pub async fn import(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Json(body): Json<StudentImportRequest>,
) -> Result<(StatusCode, Json<StudentBulkResponse>), ApiError> {
    let result = services::admin::students_bulk::import(&state, user.id, body).await?;
    let status = if result.dry_run {
        StatusCode::OK
    } else {
        StatusCode::CREATED
    };
    Ok((status, Json(result)))
}

#[utoipa::path(
    post,
    operation_id = "admin_students_bulk_update",
    path = "/admin/students/bulk-update",
    tag = "admin",
    request_body = StudentBulkUpdateRequest,
    responses(
        (status = 200, description = "Hasil pemeriksaan (`dry_run: true`) atau semua perubahan disimpan dalam satu transaksi", body = StudentBulkResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR: field `items` (jumlah baris) atau `items[<index>].<field>`; tidak ada yang diubah", body = ErrorBody),
    )
)]
pub async fn bulk_update(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Json(body): Json<StudentBulkUpdateRequest>,
) -> Result<Json<StudentBulkResponse>, ApiError> {
    Ok(Json(
        services::admin::students_bulk::bulk_update(&state, user.id, body).await?,
    ))
}

#[utoipa::path(
    get,
    operation_id = "admin_students_detail",
    path = "/admin/students/{id}",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id siswa")),
    responses(
        (status = 200, description = "Detail siswa", body = StudentItem),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
    )
)]
pub async fn detail(
    State(state): State<AppState>,
    _user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
) -> Result<Json<StudentItem>, ApiError> {
    Ok(Json(services::admin::students::get(&state, id).await?))
}

#[utoipa::path(
    patch,
    operation_id = "admin_students_update",
    path = "/admin/students/{id}",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id siswa")),
    request_body = UpdateStudentRequest,
    responses(
        (status = 200, description = "Siswa diubah (termasuk pindah kelas)", body = StudentItem),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR per field", body = ErrorBody),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateStudentRequest>,
) -> Result<Json<StudentItem>, ApiError> {
    Ok(Json(
        services::admin::students::update(&state, user.id, id, body).await?,
    ))
}

#[utoipa::path(
    post,
    operation_id = "admin_students_reset_password",
    path = "/admin/students/{id}/reset-password",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id siswa")),
    request_body = ResetPasswordRequest,
    responses(
        (status = 204, description = "Password diganti, semua sesi siswa dihapus"),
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
    services::admin::students::reset_password(&state, user.id, id, &body.password).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    operation_id = "admin_students_deactivate",
    path = "/admin/students/{id}/deactivate",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id siswa")),
    responses(
        (status = 200, description = "Siswa dinonaktifkan; sesi dihapus; riwayat tetap (FR-47)", body = StudentItem),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
    )
)]
pub async fn deactivate(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
) -> Result<Json<StudentItem>, ApiError> {
    Ok(Json(
        services::admin::students::set_status(&state, user.id, id, AccountStatus::Inactive).await?,
    ))
}

#[utoipa::path(
    post,
    operation_id = "admin_students_activate",
    path = "/admin/students/{id}/activate",
    tag = "admin",
    params(("id" = Uuid, Path, description = "Id siswa")),
    responses(
        (status = 200, description = "Siswa diaktifkan kembali (idempoten)", body = StudentItem),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
    )
)]
pub async fn activate(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Path(id): Path<Uuid>,
) -> Result<Json<StudentItem>, ApiError> {
    Ok(Json(
        services::admin::students::set_status(&state, user.id, id, AccountStatus::Active).await?,
    ))
}
