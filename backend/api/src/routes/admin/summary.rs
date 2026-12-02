//! `GET /admin/summary` (FR-41) plus the "Persiapan sekolah" checklist
//! (PRD 6A.1).

use axum::{Json, Router, extract::State, routing::get};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{
    auth::{RequireRole, SuperAdmin},
    error::{ApiError, ErrorBody},
    services,
    state::AppState,
};

/// Angka ringkasan dashboard super admin.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SummaryResponse {
    pub teachers_active: i64,
    pub teachers_inactive: i64,
    pub students_active: i64,
    pub students_inactive: i64,
    /// Akun pengawas aktif (FR-54, S10).
    pub active_proctors: i64,
    pub classes_active: i64,
    pub classes_archived: i64,
    pub subjects_active: i64,
    /// Room berstatus Aktif saat ini.
    pub active_rooms: i64,
    /// Attempt yang sedang berjalan (belum dikirim) di room Aktif.
    pub students_in_progress: i64,
    pub checklist: SetupChecklist,
}

/// Status tiap langkah PRD 6A.1; langkah lain diturunkan dari angka di atas.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SetupChecklist {
    /// `true` bila profil/tampilan sudah pernah diubah setelah setup (logo, warna, NPSN, dsb.).
    pub profile_done: bool,
    /// Kelas aktif yang belum punya satu pun guru pengampu.
    pub classes_without_assignment: i64,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/admin/summary", get(summary))
}

#[utoipa::path(
    get,
    operation_id = "admin_summary",
    path = "/admin/summary",
    tag = "admin",
    responses(
        (status = 200, description = "Angka ringkasan + checklist persiapan", body = SummaryResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN: bukan super admin", body = ErrorBody),
    )
)]
pub async fn summary(
    State(state): State<AppState>,
    _user: RequireRole<SuperAdmin>,
) -> Result<Json<SummaryResponse>, ApiError> {
    Ok(Json(services::admin::summary::get(&state).await?))
}
