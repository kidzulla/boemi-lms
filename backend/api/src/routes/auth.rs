//! `POST /auth/login`, `POST /auth/logout`, `GET /me` (`docs/TRD.md` 5, 7).

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
};
use axum_extra::extract::cookie::CookieJar;
use boemi_domain::auth::Role;
use boemi_infra::repos::school_profile;
use serde::{Deserialize, Serialize};
use tower_governor::GovernorLayer;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, CurrentUser, clear_session_cookie, session_cookie},
    error::{ApiError, ErrorBody},
    services,
    state::AppState,
};

#[derive(Debug, Deserialize, ToSchema)]
pub struct LoginRequest {
    #[schema(example = "admin")]
    pub username: String,
    #[schema(example = "rahasia-kuat", format = Password)]
    pub password: String,
}

/// Sekolah tempat akun ini terdaftar (satu instalasi = satu sekolah).
#[derive(Debug, Serialize, ToSchema)]
pub struct SchoolSummary {
    #[schema(example = "SMP Nusantara 1")]
    pub name: String,
}

/// Profil akun yang sedang login + peran + sekolah.
#[derive(Debug, Serialize, ToSchema)]
pub struct MeResponse {
    pub id: Uuid,
    #[schema(example = "admin")]
    pub username: String,
    #[schema(example = "Operator Sekolah")]
    pub full_name: String,
    pub role: Role,
    /// Hanya terisi untuk siswa.
    pub class_id: Option<Uuid>,
    pub school: SchoolSummary,
}

pub fn router(state: &AppState) -> Router<AppState> {
    // Per-IP limit only when LOGIN_RATE_LIMIT_PER_MINUTE > 0 (off by default
    // since S9); the account lockout in services::auth always applies.
    let login_route = match &state.login_limiter {
        Some(limiter) => {
            post(login).layer(GovernorLayer::new(limiter.clone()).error_handler(|err| {
                tracing::warn!(%err, "login rate limit");
                ApiError::new(boemi_domain::ErrorCode::RateLimited).into_response()
            }))
        }
        None => post(login),
    };
    Router::new()
        .route("/auth/login", login_route)
        .route("/auth/logout", post(logout))
        .route("/me", get(me))
}

#[utoipa::path(
    post,
    path = "/auth/login",
    tag = "auth",
    request_body = LoginRequest,
    responses(
        (status = 200, description = "Login berhasil; cookie sesi `boemi_session` di-set", body = MeResponse),
        (status = 401, description = "UNAUTHENTICATED: username atau password salah", body = ErrorBody),
        (status = 403, description = "FORBIDDEN: akun nonaktif (FR-47)", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR: username/password kosong", body = ErrorBody),
        (status = 429, description = "RATE_LIMITED: akun dikunci 15 menit setelah 10 kali gagal, atau melebihi LOGIN_RATE_LIMIT_PER_MINUTE per IP bila diaktifkan (bawaan mati)", body = ErrorBody),
    )
)]
pub async fn login(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(body): Json<LoginRequest>,
) -> Result<(CookieJar, Json<MeResponse>), ApiError> {
    let outcome = services::auth::login(&state, &body.username, &body.password).await?;
    let jar = jar.add(session_cookie(
        outcome.token.as_str(),
        state.config.cookie_secure,
    ));
    let me = me_response(&state, outcome.user).await?;
    Ok((jar, Json(me)))
}

#[utoipa::path(
    post,
    path = "/auth/logout",
    tag = "auth",
    responses((status = 204, description = "Sesi dihapus dan cookie dikosongkan (idempoten)"))
)]
pub async fn logout(
    State(state): State<AppState>,
    jar: CookieJar,
    current: Option<CurrentUser>,
) -> Result<(StatusCode, CookieJar), ApiError> {
    if let Some(current) = current {
        services::auth::logout(&state, &current.token_hash, current.user.id).await?;
    }
    let jar = jar.add(clear_session_cookie(state.config.cookie_secure));
    Ok((StatusCode::NO_CONTENT, jar))
}

#[utoipa::path(
    get,
    path = "/me",
    tag = "auth",
    responses(
        (status = 200, description = "Profil akun yang sedang login", body = MeResponse),
        (status = 401, description = "UNAUTHENTICATED: tidak ada sesi atau sudah kedaluwarsa", body = ErrorBody),
    )
)]
pub async fn me(
    State(state): State<AppState>,
    current: CurrentUser,
) -> Result<Json<MeResponse>, ApiError> {
    Ok(Json(me_response(&state, current.user).await?))
}

async fn me_response(state: &AppState, user: AuthUser) -> Result<MeResponse, ApiError> {
    let school = school_profile::find(&state.pool).await?;
    Ok(MeResponse {
        id: user.id,
        username: user.username,
        full_name: user.full_name,
        role: user.role,
        class_id: user.class_id,
        school: SchoolSummary {
            name: school.map(|s| s.name).unwrap_or_default(),
        },
    })
}
