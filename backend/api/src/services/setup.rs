//! First-run wizard (ADR-08): one school profile + the single super admin.

use boemi_domain::{
    ErrorCode,
    auth::{AccountStatus, Role},
    setup::{SetupInput, validate_setup_input},
};
use boemi_infra::repos::{audit, school_profile, users};
use serde_json::json;
use subtle::ConstantTimeEq;
use uuid::Uuid;

use crate::{error::ApiError, state::AppState};

pub struct SetupResult {
    pub school_name: String,
    pub admin_username: String,
}

pub async fn is_done(state: &AppState) -> Result<bool, ApiError> {
    Ok(school_profile::exists(&state.pool).await?)
}

/// Runs the wizard. Order of checks: already done → token → fields → create.
pub async fn run(
    state: &AppState,
    token: &str,
    input: SetupInput<'_>,
) -> Result<SetupResult, ApiError> {
    if is_done(state).await? {
        return Err(ApiError::new(ErrorCode::SetupAlreadyDone));
    }
    verify_token(state, token)?;
    validate_setup_input(&input)?;

    let school_name = input.school_name.trim().to_owned();
    let full_name = input.admin_full_name.trim().to_owned();
    let username = input.admin_username.trim().to_owned();
    let password_hash = state.hasher.hash(input.admin_password).await?;
    let admin_id = Uuid::now_v7();

    let mut tx = state.pool.begin().await?;
    school_profile::lock_for_setup(&mut tx).await?;
    if school_profile::exists(&mut *tx).await? {
        return Err(ApiError::new(ErrorCode::SetupAlreadyDone));
    }
    users::insert(
        &mut *tx,
        &users::NewUser {
            id: admin_id,
            role: Role::SuperAdmin,
            username: &username,
            password_hash: &password_hash,
            full_name: &full_name,
            nisn: None,
            class_id: None,
            status: AccountStatus::Active,
        },
    )
    .await
    .map_err(map_insert_error)?;
    school_profile::insert_initial(&mut *tx, &school_name, admin_id).await?;
    audit::insert(
        &mut *tx,
        &audit::AuditEntry {
            actor_id: Some(admin_id),
            action: "setup.completed",
            entity: "school_profile",
            entity_id: Some("1".to_owned()),
            payload: json!({ "school_name": school_name, "admin_username": username }),
        },
    )
    .await?;
    tx.commit().await?;

    tracing::info!(%admin_id, "setup wizard completed");
    Ok(SetupResult {
        school_name,
        admin_username: username,
    })
}

/// Constant-time comparison against `SETUP_TOKEN`. A missing token means
/// setup cannot run at all; the operator must fix `.env`.
fn verify_token(state: &AppState, token: &str) -> Result<(), ApiError> {
    let Some(expected) = state.config.setup_token.as_deref() else {
        tracing::error!("SETUP_TOKEN tidak diset; wizard setup tidak bisa dijalankan");
        return Err(ApiError::new(ErrorCode::SetupTokenInvalid));
    };
    let token = token.trim();
    let same_len = token.len() == expected.len();
    let same_bytes: bool = token.as_bytes().ct_eq(expected.as_bytes()).into();
    if same_len && same_bytes {
        Ok(())
    } else {
        Err(ApiError::new(ErrorCode::SetupTokenInvalid))
    }
}

/// The partial unique index `one_super_admin` (ADR-11) is the last line of
/// defence against two concurrent setups.
fn map_insert_error(err: sqlx::Error) -> ApiError {
    match &err {
        sqlx::Error::Database(db) if db.constraint() == Some("one_super_admin") => {
            ApiError::new(ErrorCode::SetupAlreadyDone)
        }
        _ => err.into(),
    }
}
