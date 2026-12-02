//! Super admin flows (`docs/TRD.md` 6.10): every mutation runs in one
//! transaction and is written to `audit_logs`. Shared helpers live here.

pub mod classes;
pub mod proctors;
pub mod school_profile;
pub mod students;
pub mod students_bulk;
pub mod subjects;
pub mod summary;
pub mod system;
pub mod teachers;
pub mod teaching;
pub mod update_check;

use boemi_domain::{ErrorCode, auth::Role};
use boemi_infra::repos::{audit, sessions, users};
use serde_json::json;
use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{error::ApiError, state::AppState};

pub const USERNAME_TAKEN_MESSAGE: &str = "Username sudah dipakai. Pilih username lain.";
pub const NISN_TAKEN_MESSAGE: &str = "NISN sudah dipakai siswa aktif lain.";
/// Reactivating a student whose NISN is now held by another active student
/// (ADR-14).
pub const NISN_TAKEN_ON_ACTIVATE_MESSAGE: &str =
    "NISN siswa ini sudah dipakai siswa aktif lain. Ubah NISN-nya dulu sebelum mengaktifkan.";

pub(crate) fn not_found() -> ApiError {
    ApiError::with_message(ErrorCode::NotFound, "Data tidak ditemukan")
}

/// Maps unique-index violations on `users` to per-field messages (FR-46).
pub(crate) fn map_user_unique(err: sqlx::Error) -> ApiError {
    match &err {
        sqlx::Error::Database(db) if db.constraint() == Some("users_username_key") => {
            ApiError::field("username", USERNAME_TAKEN_MESSAGE)
        }
        sqlx::Error::Database(db) if db.constraint() == Some("users_nisn_student") => {
            ApiError::field("nisn", NISN_TAKEN_MESSAGE)
        }
        _ => err.into(),
    }
}

pub(crate) async fn record(
    exec: impl PgExecutor<'_>,
    actor: Uuid,
    action: &str,
    entity: &str,
    entity_id: Uuid,
    payload: serde_json::Value,
) -> Result<(), ApiError> {
    audit::insert(
        exec,
        &audit::AuditEntry {
            actor_id: Some(actor),
            action,
            entity,
            entity_id: Some(entity_id.to_string()),
            payload,
        },
    )
    .await?;
    Ok(())
}

/// Password reset for a teacher or student (ADR-12): validate, hash,
/// replace, delete every session of that account, audit.
pub(crate) async fn reset_password_for(
    state: &AppState,
    actor: Uuid,
    role: Role,
    id: Uuid,
    password: &str,
) -> Result<(), ApiError> {
    let account = users::find_account(&state.pool, role, id)
        .await?
        .ok_or_else(not_found)?;
    boemi_domain::auth::validate_new_password(password)?;
    let hash = state.hasher.hash(password).await?;
    let mut tx = state.pool.begin().await?;
    users::reset_credentials(&mut *tx, account.id, &hash, None).await?;
    let removed = sessions::delete_for_user(&mut *tx, account.id).await?;
    record(
        &mut *tx,
        actor,
        &format!("{}.password_reset", role.as_str()),
        "user",
        account.id,
        json!({ "sessions_removed": removed }),
    )
    .await?;
    tx.commit().await?;
    state.sessions.invalidate_user(account.id).await;
    Ok(())
}

pub(crate) fn now() -> OffsetDateTime {
    OffsetDateTime::now_utc()
}
