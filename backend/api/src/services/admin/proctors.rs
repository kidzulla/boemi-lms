//! Proctor accounts (FR-54, ADR-15, `docs/TRD.md` 6.10): same rules as
//! teacher accounts (ADR-12) minus teaching assignments and rooms.

use boemi_domain::{
    admin::{TeacherInput, validate_teacher},
    auth::{AccountStatus, Role, validate_new_password},
};
use boemi_infra::repos::{
    sessions,
    users::{self, AccountQuery, AccountRow, StatusScope},
};
use serde_json::json;
use uuid::Uuid;

use super::{map_user_unique, not_found, record, reset_password_for, teachers::status_scope};
use crate::{
    error::ApiError,
    routes::admin::{
        AccountListQuery, PageMeta, paging,
        proctors::{CreateProctorRequest, ProctorItem, ProctorListResponse, UpdateProctorRequest},
        search_term,
    },
    state::AppState,
};

fn to_item(r: AccountRow) -> ProctorItem {
    ProctorItem {
        id: r.id,
        full_name: r.full_name,
        username: r.username,
        status: r.status,
        created_at: r.created_at,
        last_login_at: r.last_login_at,
    }
}

async fn find(state: &AppState, id: Uuid) -> Result<AccountRow, ApiError> {
    users::find_account(&state.pool, Role::Proctor, id)
        .await?
        .ok_or_else(not_found)
}

pub async fn list(
    state: &AppState,
    query: AccountListQuery,
) -> Result<ProctorListResponse, ApiError> {
    let (page, per_page) = paging(query.page, query.per_page);
    let q = search_term(query.q);
    let scope = status_scope(query.status);
    let counts = users::account_counts(&state.pool, Role::Proctor, None, q.as_deref()).await?;
    let total = match scope {
        StatusScope::Active => counts.active,
        StatusScope::Inactive => counts.inactive,
        StatusScope::All => counts.active + counts.inactive,
    };
    let rows = users::select_accounts(
        &state.pool,
        AccountQuery {
            role: Role::Proctor,
            scope,
            class_id: None,
            q: q.as_deref(),
            id: None,
            limit: i64::from(per_page),
            offset: i64::from((page - 1) * per_page),
        },
    )
    .await?;
    Ok(ProctorListResponse {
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

pub async fn get(state: &AppState, id: Uuid) -> Result<ProctorItem, ApiError> {
    Ok(to_item(find(state, id).await?))
}

pub async fn create(
    state: &AppState,
    actor: Uuid,
    body: CreateProctorRequest,
) -> Result<ProctorItem, ApiError> {
    let full_name = body.full_name.trim().to_owned();
    let username = body.username.trim().to_owned();
    // Proctor accounts carry the same fields and rules as teacher accounts.
    validate_teacher(&TeacherInput {
        full_name: &full_name,
        username: &username,
    })?;
    validate_new_password(&body.password)?;
    let hash = state.hasher.hash(&body.password).await?;
    let id = Uuid::now_v7();

    let mut tx = state.pool.begin().await?;
    users::insert(
        &mut *tx,
        &users::NewUser {
            id,
            role: Role::Proctor,
            username: &username,
            password_hash: &hash,
            full_name: &full_name,
            nisn: None,
            class_id: None,
            status: AccountStatus::Active,
        },
    )
    .await
    .map_err(map_user_unique)?;
    record(
        &mut *tx,
        actor,
        "proctor.created",
        "user",
        id,
        json!({ "username": username, "full_name": full_name }),
    )
    .await?;
    tx.commit().await?;
    get(state, id).await
}

pub async fn update(
    state: &AppState,
    actor: Uuid,
    id: Uuid,
    body: UpdateProctorRequest,
) -> Result<ProctorItem, ApiError> {
    let current = find(state, id).await?;
    let full_name = body
        .full_name
        .map(|s| s.trim().to_owned())
        .unwrap_or_else(|| current.full_name.clone());
    let username = body
        .username
        .map(|s| s.trim().to_owned())
        .unwrap_or_else(|| current.username.clone());
    validate_teacher(&TeacherInput {
        full_name: &full_name,
        username: &username,
    })?;

    let mut tx = state.pool.begin().await?;
    users::update_account(&mut *tx, id, &full_name, &username, None, None)
        .await
        .map_err(map_user_unique)?;
    record(
        &mut *tx,
        actor,
        "proctor.updated",
        "user",
        id,
        json!({ "from": { "username": current.username, "full_name": current.full_name },
                "to": { "username": username, "full_name": full_name } }),
    )
    .await?;
    tx.commit().await?;
    // The session cache carries username/full_name; refresh it.
    state.sessions.invalidate_user(id).await;
    get(state, id).await
}

pub async fn reset_password(
    state: &AppState,
    actor: Uuid,
    id: Uuid,
    password: &str,
) -> Result<(), ApiError> {
    reset_password_for(state, actor, Role::Proctor, id, password).await
}

/// Deactivation (FR-54, 6.10): no rooms are affected; every session of the
/// proctor is deleted. Idempotent.
pub async fn deactivate(state: &AppState, actor: Uuid, id: Uuid) -> Result<ProctorItem, ApiError> {
    let current = find(state, id).await?;
    let mut tx = state.pool.begin().await?;
    users::set_status(&mut *tx, id, AccountStatus::Inactive).await?;
    let removed = sessions::delete_for_user(&mut *tx, id).await?;
    if current.status.is_active() || removed > 0 {
        record(
            &mut *tx,
            actor,
            "proctor.deactivated",
            "user",
            id,
            json!({ "username": current.username, "sessions_removed": removed }),
        )
        .await?;
    }
    tx.commit().await?;
    state.sessions.invalidate_user(id).await;
    get(state, id).await
}

pub async fn activate(state: &AppState, actor: Uuid, id: Uuid) -> Result<ProctorItem, ApiError> {
    let current = find(state, id).await?;
    if current.status != AccountStatus::Active {
        let mut tx = state.pool.begin().await?;
        users::set_status(&mut *tx, id, AccountStatus::Active).await?;
        record(
            &mut *tx,
            actor,
            "proctor.activated",
            "user",
            id,
            json!({ "username": current.username }),
        )
        .await?;
        tx.commit().await?;
    }
    get(state, id).await
}
