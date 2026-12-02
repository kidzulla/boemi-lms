//! Student accounts (FR-44, FR-45, FR-47): class required, NISN optional
//! (blank = not known yet, filled in later via `PATCH`); moving a
//! class only touches `users.class_id` (history keeps `class_id_snapshot`).

use boemi_domain::{
    ErrorCode,
    admin::{StudentInput, normalize_nisn, validate_student},
    auth::{AccountStatus, Role, validate_new_password},
};
use boemi_infra::repos::{
    classes, sessions,
    users::{self, AccountQuery, AccountRow, StatusScope},
};
use serde_json::json;
use uuid::Uuid;

use super::{
    NISN_TAKEN_ON_ACTIVATE_MESSAGE, map_user_unique, not_found, record, reset_password_for,
    teachers::status_scope,
};
use crate::{
    error::ApiError,
    routes::admin::{
        PageMeta, StudentListQuery, paging, search_term,
        students::{CreateStudentRequest, StudentItem, StudentListResponse, UpdateStudentRequest},
    },
    state::AppState,
};

pub const CLASS_INVALID_MESSAGE: &str = "Kelas tidak aktif atau tidak ada";

fn to_item(r: AccountRow) -> StudentItem {
    StudentItem {
        id: r.id,
        full_name: r.full_name,
        username: r.username,
        nisn: r.nisn,
        class_id: r.class_id.unwrap_or_default(),
        class_name: r.class_name.unwrap_or_default(),
        academic_year: r.academic_year.unwrap_or_default(),
        status: r.status,
        created_at: r.created_at,
        last_login_at: r.last_login_at,
    }
}

async fn item(state: &AppState, id: Uuid) -> Result<StudentItem, ApiError> {
    users::find_account(&state.pool, Role::Student, id)
        .await?
        .map(to_item)
        .ok_or_else(not_found)
}

/// The class must exist and be active (ADR-13: archived classes are not
/// offered to new students).
async fn ensure_active_class(state: &AppState, class_id: Uuid) -> Result<(), ApiError> {
    match classes::find_ref(&state.pool, class_id).await? {
        Some(c) if c.archived_at.is_none() => Ok(()),
        _ => Err(ApiError::field("class_id", CLASS_INVALID_MESSAGE)),
    }
}

pub async fn list(
    state: &AppState,
    query: StudentListQuery,
) -> Result<StudentListResponse, ApiError> {
    let (page, per_page) = paging(query.page, query.per_page);
    let q = search_term(query.q);
    let scope = status_scope(query.status);
    let counts =
        users::account_counts(&state.pool, Role::Student, query.class_id, q.as_deref()).await?;
    let total = match scope {
        StatusScope::Active => counts.active,
        StatusScope::Inactive => counts.inactive,
        StatusScope::All => counts.active + counts.inactive,
    };
    let rows = users::select_accounts(
        &state.pool,
        AccountQuery {
            role: Role::Student,
            scope,
            class_id: query.class_id,
            q: q.as_deref(),
            id: None,
            limit: i64::from(per_page),
            offset: i64::from((page - 1) * per_page),
        },
    )
    .await?;
    Ok(StudentListResponse {
        items: rows.into_iter().map(to_item).collect(),
        meta: PageMeta {
            page,
            per_page,
            total,
        },
        count_active: counts.active,
        count_inactive: counts.inactive,
    })
}

pub async fn get(state: &AppState, id: Uuid) -> Result<StudentItem, ApiError> {
    item(state, id).await
}

pub async fn create(
    state: &AppState,
    actor: Uuid,
    body: CreateStudentRequest,
) -> Result<StudentItem, ApiError> {
    let full_name = body.full_name.trim().to_owned();
    let nisn = body.nisn.as_deref().and_then(normalize_nisn);
    let username = body.username.trim().to_owned();
    validate_student(&StudentInput {
        full_name: &full_name,
        nisn: nisn.as_deref(),
        username: &username,
    })?;
    ensure_active_class(state, body.class_id).await?;
    validate_new_password(&body.password)?;
    let hash = state.hasher.hash(&body.password).await?;
    let id = Uuid::now_v7();

    let mut tx = state.pool.begin().await?;
    users::insert(
        &mut *tx,
        &users::NewUser {
            id,
            role: Role::Student,
            username: &username,
            password_hash: &hash,
            full_name: &full_name,
            nisn: nisn.as_deref(),
            class_id: Some(body.class_id),
            status: AccountStatus::Active,
        },
    )
    .await
    .map_err(map_user_unique)?;
    record(
        &mut *tx,
        actor,
        "student.created",
        "user",
        id,
        json!({ "username": username, "full_name": full_name, "nisn": nisn, "class_id": body.class_id }),
    )
    .await?;
    tx.commit().await?;
    item(state, id).await
}

pub async fn update(
    state: &AppState,
    actor: Uuid,
    id: Uuid,
    body: UpdateStudentRequest,
) -> Result<StudentItem, ApiError> {
    let current = users::find_account(&state.pool, Role::Student, id)
        .await?
        .ok_or_else(not_found)?;
    let full_name = body
        .full_name
        .map(|s| s.trim().to_owned())
        .unwrap_or_else(|| current.full_name.clone());
    // Absent = keep; blank = clear (NISN not known after all).
    let nisn = match body.nisn {
        Some(s) => normalize_nisn(&s),
        None => current.nisn.clone(),
    };
    let username = body
        .username
        .map(|s| s.trim().to_owned())
        .unwrap_or_else(|| current.username.clone());
    let class_id = body.class_id.or(current.class_id).ok_or_else(not_found)?;
    validate_student(&StudentInput {
        full_name: &full_name,
        nisn: nisn.as_deref(),
        username: &username,
    })?;
    if Some(class_id) != current.class_id {
        ensure_active_class(state, class_id).await?;
    }

    let mut tx = state.pool.begin().await?;
    users::update_account(
        &mut *tx,
        id,
        &full_name,
        &username,
        nisn.as_deref(),
        Some(class_id),
    )
    .await
    .map_err(map_user_unique)?;
    record(
        &mut *tx,
        actor,
        "student.updated",
        "user",
        id,
        json!({ "from": { "username": current.username, "full_name": current.full_name,
                          "nisn": current.nisn, "class_id": current.class_id },
                "to": { "username": username, "full_name": full_name, "nisn": nisn, "class_id": class_id } }),
    )
    .await?;
    tx.commit().await?;
    state.sessions.invalidate_user(id).await;
    item(state, id).await
}

pub async fn reset_password(
    state: &AppState,
    actor: Uuid,
    id: Uuid,
    password: &str,
) -> Result<(), ApiError> {
    reset_password_for(state, actor, Role::Student, id, password).await
}

/// Deactivate (sessions removed; a running attempt is finished by the
/// sweeper when time runs out, FR-47) or reactivate. Idempotent.
pub async fn set_status(
    state: &AppState,
    actor: Uuid,
    id: Uuid,
    status: AccountStatus,
) -> Result<StudentItem, ApiError> {
    if id == actor {
        return Err(ApiError::new(ErrorCode::CannotModifySelf));
    }
    let current = users::find_account(&state.pool, Role::Student, id)
        .await?
        .ok_or_else(not_found)?;
    if current.status == status {
        return Ok(to_item(current));
    }
    let mut tx = state.pool.begin().await?;
    users::set_status(&mut *tx, id, status)
        .await
        .map_err(|err| match &err {
            sqlx::Error::Database(db) if db.constraint() == Some("users_nisn_student") => {
                ApiError::field("nisn", NISN_TAKEN_ON_ACTIVATE_MESSAGE)
            }
            _ => err.into(),
        })?;
    let removed = if status == AccountStatus::Inactive {
        sessions::delete_for_user(&mut *tx, id).await?
    } else {
        0
    };
    record(
        &mut *tx,
        actor,
        if status == AccountStatus::Inactive {
            "student.deactivated"
        } else {
            "student.activated"
        },
        "user",
        id,
        json!({ "username": current.username, "sessions_removed": removed }),
    )
    .await?;
    tx.commit().await?;
    state.sessions.invalidate_user(id).await;
    item(state, id).await
}
