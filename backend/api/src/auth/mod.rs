//! HTTP side of authentication: session cookie, extractors (`CurrentUser`,
//! `RequireRole<…>`), and the CSRF header check.

pub mod cookie;
pub mod csrf;
pub mod extract;

pub use cookie::{SESSION_COOKIE, clear_session_cookie, session_cookie};
pub use extract::{
    AuthUser, CurrentUser, Monitor, Proctor, RequireRole, RoleMarker, Student, SuperAdmin, Teacher,
};
