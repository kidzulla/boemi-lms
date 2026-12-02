//! Axum extractors for RBAC (`docs/TRD.md` 7): `CurrentUser` resolves the
//! session cookie; `RequireRole<Teacher>` additionally checks the role.
//! Ownership checks (e.g. `rooms.teacher_id = user.id`) belong to services.

use std::{marker::PhantomData, ops::Deref};

use axum::{
    extract::{FromRequestParts, OptionalFromRequestParts},
    http::request::Parts,
};
use axum_extra::extract::cookie::CookieJar;
use boemi_domain::{ErrorCode, auth::Role};
use boemi_infra::{TokenHash, hash_token};
use uuid::Uuid;

use crate::{auth::cookie::SESSION_COOKIE, error::ApiError, services, state::AppState};

/// The authenticated account behind a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthUser {
    pub id: Uuid,
    pub username: String,
    pub full_name: String,
    pub role: Role,
    pub class_id: Option<Uuid>,
}

/// Any logged-in user (every role). Rejects with `401 UNAUTHENTICATED`.
#[derive(Debug, Clone)]
pub struct CurrentUser {
    pub user: AuthUser,
    /// Needed by logout to delete exactly this session.
    pub token_hash: TokenHash,
}

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let jar = CookieJar::from_headers(&parts.headers);
        let token = jar
            .get(SESSION_COOKIE)
            .map(|c| c.value())
            .filter(|v| !v.is_empty())
            .ok_or_else(|| ApiError::new(ErrorCode::Unauthenticated))?;
        let token_hash = hash_token(token);
        let session = services::auth::resolve_session(state, &token_hash)
            .await?
            .ok_or_else(|| ApiError::new(ErrorCode::Unauthenticated))?;
        if !session.status.is_active() {
            // Sessions are deleted on deactivation; this only covers the
            // cache window. Treated like no session at all.
            return Err(ApiError::new(ErrorCode::Unauthenticated));
        }
        Ok(Self {
            user: AuthUser {
                id: session.user_id,
                username: session.username,
                full_name: session.full_name,
                role: session.role,
                class_id: session.class_id,
            },
            token_hash,
        })
    }
}

/// `Option<CurrentUser>`: `None` for missing or invalid sessions, an error
/// only when the lookup itself fails.
impl OptionalFromRequestParts<AppState> for CurrentUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Option<Self>, Self::Rejection> {
        match <Self as FromRequestParts<AppState>>::from_request_parts(parts, state).await {
            Ok(user) => Ok(Some(user)),
            Err(err) if err.code == ErrorCode::Unauthenticated => Ok(None),
            Err(err) => Err(err),
        }
    }
}

/// Marker types select the accepted roles at compile time:
/// `RequireRole<Teacher>`, or `RequireRole<Monitor>` for proctor + teacher.
pub trait RoleMarker: Send + Sync + 'static {
    /// Roles this marker accepts.
    const ROLES: &'static [Role];

    fn allows(role: Role) -> bool {
        Self::ROLES.contains(&role)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SuperAdmin;
#[derive(Debug, Clone, Copy)]
pub struct Teacher;
#[derive(Debug, Clone, Copy)]
pub struct Student;
/// Pengawas only (ADR-15).
#[derive(Debug, Clone, Copy)]
pub struct Proctor;
/// Read-only exam monitoring (`/monitor/*`, ADR-15): proctors and teachers.
/// Super admins and students are refused.
#[derive(Debug, Clone, Copy)]
pub struct Monitor;

impl RoleMarker for SuperAdmin {
    const ROLES: &'static [Role] = &[Role::SuperAdmin];
}
impl RoleMarker for Teacher {
    const ROLES: &'static [Role] = &[Role::Teacher];
}
impl RoleMarker for Student {
    const ROLES: &'static [Role] = &[Role::Student];
}
impl RoleMarker for Proctor {
    const ROLES: &'static [Role] = &[Role::Proctor];
}
impl RoleMarker for Monitor {
    const ROLES: &'static [Role] = &[Role::Proctor, Role::Teacher];
}

/// Logged-in user whose role is accepted by `R`. Rejects with `401` when there
/// is no session and `403 FORBIDDEN` when the role is not accepted.
#[derive(Debug, Clone)]
pub struct RequireRole<R: RoleMarker> {
    pub user: AuthUser,
    pub token_hash: TokenHash,
    _role: PhantomData<R>,
}

impl<R: RoleMarker> FromRequestParts<AppState> for RequireRole<R> {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let current =
            <CurrentUser as FromRequestParts<AppState>>::from_request_parts(parts, state).await?;
        if !R::allows(current.user.role) {
            return Err(ApiError::new(ErrorCode::Forbidden));
        }
        Ok(Self {
            user: current.user,
            token_hash: current.token_hash,
            _role: PhantomData,
        })
    }
}

impl<R: RoleMarker> Deref for RequireRole<R> {
    type Target = AuthUser;

    fn deref(&self) -> &Self::Target {
        &self.user
    }
}
