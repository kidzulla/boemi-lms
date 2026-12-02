//! Session cookie (`docs/TRD.md` 7): `HttpOnly; Secure; SameSite=Lax`.
//!
//! The cookie carries no `Max-Age`: the server-side `sessions.expires_at`
//! (12 h, extended while active) is the source of truth, so a sliding TTL
//! does not require re-issuing the cookie on every request.

use axum_extra::extract::cookie::{Cookie, SameSite};

pub const SESSION_COOKIE: &str = "boemi_session";

pub fn session_cookie(token: &str, secure: bool) -> Cookie<'static> {
    Cookie::build((SESSION_COOKIE, token.to_owned()))
        .http_only(true)
        .secure(secure)
        .same_site(SameSite::Lax)
        .path("/")
        .build()
}

/// Expired cookie that makes the browser drop the session.
pub fn clear_session_cookie(secure: bool) -> Cookie<'static> {
    Cookie::build((SESSION_COOKIE, ""))
        .http_only(true)
        .secure(secure)
        .same_site(SameSite::Lax)
        .path("/")
        .max_age(time::Duration::ZERO)
        .build()
}
