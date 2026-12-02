//! Logic behind `boemi-admin reset-superadmin` (ADR-08, ADR-11): the only
//! way to recover the single super admin account. Kept in the library so the
//! integration tests exercise exactly what the binary runs.

use boemi_domain::{DomainError, auth::validate_new_password, setup::validate_username};
use boemi_infra::{
    PasswordHashError, PasswordHasher,
    repos::{audit, sessions, users},
};
use serde_json::json;
use sqlx::PgPool;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ResetError {
    #[error("belum ada super admin; jalankan wizard /setup lebih dulu")]
    NoSuperAdmin,
    #[error("{}", .0.message)]
    WeakPassword(DomainError),
    #[error("username tidak valid: {0}")]
    InvalidUsername(String),
    #[error("username sudah dipakai akun lain")]
    UsernameTaken,
    #[error(transparent)]
    Hash(#[from] PasswordHashError),
    #[error("database: {0}")]
    Db(#[from] sqlx::Error),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResetOutcome {
    pub username: String,
    pub sessions_removed: u64,
}

/// Sets a new password (and optionally username) for the super admin, clears
/// its lockout, deletes all of its sessions, and writes an audit entry.
pub async fn reset_superadmin(
    pool: &PgPool,
    hasher: &PasswordHasher,
    new_username: Option<&str>,
    new_password: &str,
) -> Result<ResetOutcome, ResetError> {
    validate_new_password(new_password).map_err(ResetError::WeakPassword)?;
    let new_username = new_username.map(str::trim).filter(|u| !u.is_empty());
    if let Some(username) = new_username {
        validate_username(username).map_err(ResetError::InvalidUsername)?;
    }

    let admin = users::find_super_admin(pool)
        .await?
        .ok_or(ResetError::NoSuperAdmin)?;
    let password_hash = hasher.hash(new_password).await?;

    let mut tx = pool.begin().await?;
    users::reset_credentials(&mut *tx, admin.id, &password_hash, new_username)
        .await
        .map_err(|err| match &err {
            sqlx::Error::Database(db) if db.constraint() == Some("users_username_key") => {
                ResetError::UsernameTaken
            }
            _ => ResetError::Db(err),
        })?;
    let sessions_removed = sessions::delete_for_user(&mut *tx, admin.id).await?;
    audit::insert(
        &mut *tx,
        &audit::AuditEntry {
            actor_id: None,
            action: "superadmin.password_reset",
            entity: "user",
            entity_id: Some(admin.id.to_string()),
            payload: json!({ "via": "cli", "username_changed": new_username.is_some() }),
        },
    )
    .await?;
    tx.commit().await?;

    Ok(ResetOutcome {
        username: new_username.map(str::to_owned).unwrap_or(admin.username),
        sessions_removed,
    })
}
