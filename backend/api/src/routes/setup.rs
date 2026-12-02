//! `GET /setup/status` and `POST /setup` (ADR-08).

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use boemi_domain::setup::SetupInput;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{error::ApiError, services, state::AppState};

/// Apakah wizard setup awal sudah pernah selesai.
#[derive(Debug, Serialize, ToSchema)]
pub struct SetupStatusResponse {
    /// `true` setelah `POST /setup` berhasil sekali; frontend mengarahkan ke `/setup` bila `false`.
    pub setup_done: bool,
}

/// Isi wizard setup: kode setup dari `install.sh`, nama sekolah, dan akun super admin pertama.
#[derive(Debug, Deserialize, ToSchema)]
pub struct SetupRequest {
    /// `SETUP_TOKEN` yang dicetak `install.sh` di server.
    #[schema(example = "k3Jd9...")]
    pub setup_token: String,
    /// Nama sekolah, wajib, maks 200 karakter (logo diunggah nanti di Profil & Tampilan Sekolah).
    #[schema(example = "SMP Nusantara 1")]
    pub school_name: String,
    /// Nama lengkap super admin, maks 100 karakter.
    #[schema(example = "Operator Sekolah")]
    pub admin_full_name: String,
    /// Username super admin: 3–32 karakter, huruf kecil/angka/titik/garis bawah/strip.
    #[schema(example = "admin")]
    pub admin_username: String,
    /// Password super admin, minimal 8 karakter (ADR-12).
    #[schema(example = "rahasia-kuat", format = Password)]
    pub admin_password: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SetupResponse {
    pub school_name: String,
    pub admin_username: String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/setup/status", get(setup_status))
        .route("/setup", post(run_setup))
}

#[utoipa::path(
    get,
    path = "/setup/status",
    tag = "setup",
    responses((status = 200, description = "Status setup awal", body = SetupStatusResponse))
)]
pub async fn setup_status(
    State(state): State<AppState>,
) -> Result<Json<SetupStatusResponse>, ApiError> {
    Ok(Json(SetupStatusResponse {
        setup_done: services::setup::is_done(&state).await?,
    }))
}

#[utoipa::path(
    post,
    path = "/setup",
    tag = "setup",
    request_body = SetupRequest,
    responses(
        (status = 201, description = "Profil sekolah dan super admin dibuat; lanjut ke /login", body = SetupResponse),
        (status = 403, description = "SETUP_TOKEN_INVALID: kode setup salah atau SETUP_TOKEN tidak diset", body = crate::error::ErrorBody),
        (status = 409, description = "SETUP_ALREADY_DONE: setup sudah pernah selesai", body = crate::error::ErrorBody),
        (status = 422, description = "VALIDATION_ERROR (detail per field) atau WEAK_PASSWORD", body = crate::error::ErrorBody),
    )
)]
pub async fn run_setup(
    State(state): State<AppState>,
    Json(body): Json<SetupRequest>,
) -> Result<(StatusCode, Json<SetupResponse>), ApiError> {
    let result = services::setup::run(
        &state,
        &body.setup_token,
        SetupInput {
            school_name: &body.school_name,
            admin_full_name: &body.admin_full_name,
            admin_username: &body.admin_username,
            admin_password: &body.admin_password,
        },
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(SetupResponse {
            school_name: result.school_name,
            admin_username: result.admin_username,
        }),
    ))
}
