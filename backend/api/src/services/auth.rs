//! Login, logout, and session resolution (`docs/TRD.md` 7).

use boemi_domain::{
    DomainError, ErrorCode, FieldError,
    auth::{session_expiry, should_extend},
};
use boemi_infra::{
    CachedSession, SessionToken, TokenHash,
    repos::{audit, sessions, users},
};
use serde_json::json;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::{auth::AuthUser, error::ApiError, state::AppState};

pub const LOCKED_MESSAGE: &str = "Terlalu banyak percobaan gagal. Coba lagi dalam 15 menit.";
pub const BAD_CREDENTIALS_MESSAGE: &str = "Username atau password salah";
pub const INACTIVE_MESSAGE: &str = "Akun ini sudah dinonaktifkan. Hubungi super admin sekolah.";

pub struct LoginOutcome {
    pub user: AuthUser,
    pub token: SessionToken,
}

fn session_ttl(state: &AppState) -> Duration {
    Duration::hours(i64::from(state.config.session_ttl_hours))
}

/// Verifies credentials, applies the lockout policy, and opens a session.
pub async fn login(
    state: &AppState,
    username: &str,
    password: &str,
) -> Result<LoginOutcome, ApiError> {
    let username = username.trim();
    let mut fields = Vec::new();
    if username.is_empty() {
        fields.push(FieldError::new("username", "Username wajib diisi"));
    }
    if password.is_empty() {
        fields.push(FieldError::new("password", "Password wajib diisi"));
    }
    if !fields.is_empty() {
        return Err(DomainError::validation(fields).into());
    }

    let now = OffsetDateTime::now_utc();
    let Some(user) = users::find_by_username(&state.pool, username).await? else {
        // Same cost as a real verification so timing does not reveal usernames.
        state.hasher.verify_dummy(password).await?;
        return Err(bad_credentials());
    };

    if user.lockout.is_locked(now) {
        return Err(ApiError::with_message(
            ErrorCode::RateLimited,
            LOCKED_MESSAGE,
        ));
    }

    if !state.hasher.verify(password, &user.password_hash).await? {
        let lockout = user.lockout.after_failure(&state.lockout, now);
        users::record_login_failure(&state.pool, user.id, lockout).await?;
        if lockout.is_locked(now) {
            audit::insert(
                &state.pool,
                &audit::AuditEntry {
                    actor_id: Some(user.id),
                    action: "auth.locked",
                    entity: "user",
                    entity_id: Some(user.id.to_string()),
                    payload: json!({ "failed_count": lockout.failed_count }),
                },
            )
            .await?;
        }
        return Err(bad_credentials());
    }

    if !user.status.is_active() {
        // Only after the password matched, so strangers cannot probe status.
        return Err(ApiError::with_message(
            ErrorCode::Forbidden,
            INACTIVE_MESSAGE,
        ));
    }

    let token = SessionToken::generate();
    let token_hash = token.hash();
    let expires_at = session_expiry(now, session_ttl(state));

    let mut tx = state.pool.begin().await?;
    users::record_login_success(&mut *tx, user.id, now).await?;
    sessions::insert(&mut *tx, &token_hash, user.id, expires_at).await?;
    audit::insert(
        &mut *tx,
        &audit::AuditEntry {
            actor_id: Some(user.id),
            action: "auth.login",
            entity: "user",
            entity_id: Some(user.id.to_string()),
            payload: json!({ "role": user.role }),
        },
    )
    .await?;
    tx.commit().await?;

    let auth_user = AuthUser {
        id: user.id,
        username: user.username.clone(),
        full_name: user.full_name.clone(),
        role: user.role,
        class_id: user.class_id,
    };
    state
        .sessions
        .insert(
            token_hash,
            CachedSession {
                user_id: user.id,
                username: user.username,
                full_name: user.full_name,
                role: user.role,
                status: user.status,
                class_id: user.class_id,
                expires_at,
            },
        )
        .await;

    Ok(LoginOutcome {
        user: auth_user,
        token,
    })
}

fn bad_credentials() -> ApiError {
    ApiError::with_message(ErrorCode::Unauthenticated, BAD_CREDENTIALS_MESSAGE)
}

/// Deletes one session (the caller's) and its cache entry.
pub async fn logout(
    state: &AppState,
    token_hash: &TokenHash,
    user_id: Uuid,
) -> Result<(), ApiError> {
    let mut tx = state.pool.begin().await?;
    sessions::delete(&mut *tx, token_hash).await?;
    audit::insert(
        &mut *tx,
        &audit::AuditEntry {
            actor_id: Some(user_id),
            action: "auth.logout",
            entity: "user",
            entity_id: Some(user_id.to_string()),
            payload: json!({}),
        },
    )
    .await?;
    tx.commit().await?;
    state.sessions.remove(token_hash).await;
    Ok(())
}

/// Cache first (60 s), then the database. Extends the TTL once less than
/// half of it is left.
pub async fn resolve_session(
    state: &AppState,
    token_hash: &TokenHash,
) -> Result<Option<CachedSession>, ApiError> {
    let now = OffsetDateTime::now_utc();
    let ttl = session_ttl(state);

    let session = match state.sessions.get(token_hash).await {
        Some(cached) if cached.expires_at > now => cached,
        _ => match sessions::find_active(&state.pool, token_hash, now).await? {
            Some(found) => {
                state.sessions.insert(*token_hash, found.clone()).await;
                found
            }
            None => {
                state.sessions.remove(token_hash).await;
                return Ok(None);
            }
        },
    };

    if should_extend(session.expires_at, now, ttl) {
        let expires_at = session_expiry(now, ttl);
        sessions::extend(&state.pool, token_hash, expires_at).await?;
        let refreshed = CachedSession {
            expires_at,
            ..session
        };
        state.sessions.insert(*token_hash, refreshed.clone()).await;
        return Ok(Some(refreshed));
    }
    Ok(Some(session))
}
