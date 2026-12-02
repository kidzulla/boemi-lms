//! CSRF defence (`docs/TRD.md` 7): `SameSite=Lax` cookies plus a mandatory
//! `X-Requested-With` header on every state-changing request. Browsers never
//! add that header on cross-site form posts, so a missing header is rejected
//! before any handler runs.

use axum::{
    extract::Request,
    http::{HeaderName, Method},
    middleware::Next,
    response::{IntoResponse, Response},
};
use boemi_domain::ErrorCode;

use crate::error::ApiError;

pub const REQUESTED_WITH: HeaderName = HeaderName::from_static("x-requested-with");

pub async fn require_requested_with(req: Request, next: Next) -> Response {
    let mutating = matches!(
        *req.method(),
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    );
    if mutating && !req.headers().contains_key(REQUESTED_WITH) {
        return ApiError::with_message(
            ErrorCode::Forbidden,
            "Header X-Requested-With wajib untuk permintaan yang mengubah data",
        )
        .into_response();
    }
    next.run(req).await
}
