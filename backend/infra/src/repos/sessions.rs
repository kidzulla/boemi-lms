//! `sessions` table: one row per login, keyed by the SHA-256 of the cookie.

use boemi_domain::auth::{AccountStatus, Role};
use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use super::decode_error;
use crate::{session_cache::CachedSession, session_token::TokenHash};

pub async fn insert(
    exec: impl PgExecutor<'_>,
    token_hash: &TokenHash,
    user_id: Uuid,
    expires_at: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO sessions (token_hash, user_id, expires_at) VALUES ($1, $2, $3)",
        &token_hash[..],
        user_id,
        expires_at,
    )
    .execute(exec)
    .await?;
    Ok(())
}

/// Session plus the user it belongs to, only while not expired at `now`.
pub async fn find_active(
    exec: impl PgExecutor<'_>,
    token_hash: &TokenHash,
    now: OffsetDateTime,
) -> Result<Option<CachedSession>, sqlx::Error> {
    let row = sqlx::query!(
        r#"SELECT s.user_id, s.expires_at, u.username::text AS "username!", u.full_name,
                  u.role::text AS "role!", u.status::text AS "status!", u.class_id
           FROM sessions s JOIN users u ON u.id = s.user_id
           WHERE s.token_hash = $1 AND s.expires_at > $2"#,
        &token_hash[..],
        now,
    )
    .fetch_optional(exec)
    .await?;
    row.map(|r| {
        Ok(CachedSession {
            user_id: r.user_id,
            username: r.username,
            full_name: r.full_name,
            role: r
                .role
                .parse::<Role>()
                .map_err(|e| decode_error(e.to_string()))?,
            status: r
                .status
                .parse::<AccountStatus>()
                .map_err(|e| decode_error(e.to_string()))?,
            class_id: r.class_id,
            expires_at: r.expires_at,
        })
    })
    .transpose()
}

pub async fn extend(
    exec: impl PgExecutor<'_>,
    token_hash: &TokenHash,
    expires_at: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE sessions SET expires_at = $2 WHERE token_hash = $1",
        &token_hash[..],
        expires_at,
    )
    .execute(exec)
    .await?;
    Ok(())
}

pub async fn delete(exec: impl PgExecutor<'_>, token_hash: &TokenHash) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM sessions WHERE token_hash = $1",
        &token_hash[..]
    )
    .execute(exec)
    .await?;
    Ok(())
}

/// Removes every session of a user (password reset, deactivation). Returns
/// how many rows were removed.
pub async fn delete_for_user(exec: impl PgExecutor<'_>, user_id: Uuid) -> Result<u64, sqlx::Error> {
    let result = sqlx::query!("DELETE FROM sessions WHERE user_id = $1", user_id)
        .execute(exec)
        .await?;
    Ok(result.rows_affected())
}

/// Housekeeping for the worker: drops expired rows.
pub async fn delete_expired(
    exec: impl PgExecutor<'_>,
    now: OffsetDateTime,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query!("DELETE FROM sessions WHERE expires_at <= $1", now)
        .execute(exec)
        .await?;
    Ok(result.rows_affected())
}
