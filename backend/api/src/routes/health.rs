use axum::{Json, Router, extract::State, http::StatusCode, response::IntoResponse, routing::get};
use serde::Serialize;
use utoipa::ToSchema;

use crate::state::AppState;

/// Status aplikasi untuk uptime monitor (`docs/TRD.md` 8).
#[derive(Debug, Serialize, ToSchema)]
pub struct HealthResponse {
    /// `ok` bila aplikasi dan database sehat, `degraded` bila database tidak terjangkau.
    #[schema(example = "ok")]
    pub status: &'static str,
    /// Versi aplikasi terpasang (`APP_VERSION` atau versi crate).
    #[schema(example = "1.0.0")]
    pub version: String,
    /// `ok` atau `error`.
    #[schema(example = "ok")]
    pub db: &'static str,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/health", get(health))
}

#[utoipa::path(
    get,
    path = "/health",
    tag = "system",
    responses(
        (status = 200, description = "Aplikasi dan database sehat", body = HealthResponse),
        (status = 503, description = "Database tidak terjangkau", body = HealthResponse),
    )
)]
pub async fn health(State(state): State<AppState>) -> impl IntoResponse {
    let db_ok = sqlx::query_scalar!(r#"SELECT 1 AS "one!""#)
        .fetch_one(&state.pool)
        .await
        .is_ok();

    let body = HealthResponse {
        status: if db_ok { "ok" } else { "degraded" },
        version: state.config.app_version.clone(),
        db: if db_ok { "ok" } else { "error" },
    };
    let code = if db_ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (code, Json(body))
}
