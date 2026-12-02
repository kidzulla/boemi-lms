//! `GET /admin/system` (ADR-09, `docs/TRD.md` 5): halaman `/admin/sistem`.

use axum::{Json, Router, extract::State, routing::get};
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::{
    auth::{RequireRole, SuperAdmin},
    error::ErrorBody,
    services,
    state::AppState,
};

/// Info sistem untuk operator sekolah.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SystemResponse {
    /// Versi aplikasi terpasang (`APP_VERSION`).
    #[schema(example = "1.0.0")]
    pub app_version: String,
    #[serde(with = "time::serde::rfc3339")]
    pub server_now: OffsetDateTime,
    pub backup: BackupStatus,
    /// `null` bila disk tidak bisa dibaca.
    pub disk: Option<DiskUsage>,
    pub update: UpdateInfo,
}

/// Penanda yang ditulis `backup.sh` di `BACKUP_DIR`.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct BackupStatus {
    /// Backup terakhir yang berhasil; `null` bila belum pernah.
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_success_at: Option<OffsetDateTime>,
    /// Ada bila backup terakhir gagal (dihapus lagi saat backup berikutnya berhasil).
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_failure_at: Option<OffsetDateTime>,
    /// `false` bila folder backup tidak terlihat dari aplikasi (belum di-mount / belum ada).
    pub readable: bool,
}

/// Disk tempat gambar disimpan (disk server pada pemasangan Docker).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct DiskUsage {
    pub total_bytes: u64,
    pub free_bytes: u64,
    /// 0–100; alarm TRD 8 di atas 75.
    pub used_percent: u8,
}

/// Hasil cek versi baru (ADR-09, `UPDATE_CHECK`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum UpdateCheckStatus {
    /// `UPDATE_CHECK=false`.
    Disabled,
    /// Sumber daftar rilis belum diatur.
    NotConfigured,
    UpToDate,
    Available,
    /// Daftar rilis tidak bisa dihubungi.
    Failed,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct UpdateInfo {
    pub status: UpdateCheckStatus,
    pub latest_version: Option<String>,
    pub release_url: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub checked_at: Option<OffsetDateTime>,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/admin/system", get(system))
}

#[utoipa::path(
    get,
    operation_id = "admin_system",
    path = "/admin/system",
    tag = "admin",
    responses(
        (status = 200, description = "Versi terpasang, cek versi baru, backup terakhir, sisa disk", body = SystemResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN: bukan super admin", body = ErrorBody),
    )
)]
pub async fn system(
    State(state): State<AppState>,
    _user: RequireRole<SuperAdmin>,
) -> Json<SystemResponse> {
    Json(services::admin::system::get(&state).await)
}
