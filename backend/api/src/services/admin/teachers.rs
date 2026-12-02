//! Teacher accounts (FR-43, FR-45, FR-47, `docs/TRD.md` 6.10).

use std::collections::HashMap;

use boemi_domain::{
    ErrorCode,
    admin::{TeacherInput, validate_teacher},
    auth::{AccountStatus, Role, validate_new_password},
};
use boemi_infra::repos::{
    rooms, sessions, teaching_assignments as ta,
    users::{self, AccountQuery, AccountRow, StatusScope},
};
use serde_json::json;
use uuid::Uuid;

use super::{map_user_unique, not_found, now, record, reset_password_for};
use crate::{
    error::ApiError,
    routes::admin::{
        AccountFilter, AccountListQuery, PageMeta, paging, search_term,
        teachers::{
            ActiveRoomSummary, CreateTeacherRequest, DeactivateTeacherResponse, TeacherDetail,
            TeacherItem, TeacherListResponse, TeachingSummary, UpdateTeacherRequest,
        },
    },
    services::attempts,
    state::AppState,
};

pub(crate) fn status_scope(filter: Option<AccountFilter>) -> StatusScope {
    match filter.unwrap_or_default() {
        AccountFilter::Active => StatusScope::Active,
        AccountFilter::Inactive => StatusScope::Inactive,
        AccountFilter::All => StatusScope::All,
    }
}

/// Builds items for a page of rows with two extra queries (assignments and
/// active room counts) instead of N+1.
async fn to_items(state: &AppState, rows: Vec<AccountRow>) -> Result<Vec<TeacherItem>, ApiError> {
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let mut teaching: HashMap<Uuid, Vec<TeachingSummary>> = HashMap::new();
    for row in ta::summary_for_teachers(&state.pool, &ids).await? {
        let entry = teaching.entry(row.teacher_id).or_default();
        match entry
            .iter_mut()
            .find(|s| s.subject_name == row.subject_name)
        {
            Some(s) => s.class_names.push(row.class_name),
            None => entry.push(TeachingSummary {
                subject_name: row.subject_name,
                class_names: vec![row.class_name],
            }),
        }
    }
    let active_rooms: HashMap<Uuid, i64> = rooms::count_active_for_teachers(&state.pool, &ids)
        .await?
        .into_iter()
        .collect();
    Ok(rows
        .into_iter()
        .map(|r| TeacherItem {
            active_rooms: active_rooms.get(&r.id).copied().unwrap_or(0),
            teaching: teaching.remove(&r.id).unwrap_or_default(),
            id: r.id,
            full_name: r.full_name,
            username: r.username,
            status: r.status,
            created_at: r.created_at,
            last_login_at: r.last_login_at,
        })
        .collect())
}

async fn item(state: &AppState, id: Uuid) -> Result<TeacherItem, ApiError> {
    let row = users::find_account(&state.pool, Role::Teacher, id)
        .await?
        .ok_or_else(not_found)?;
    to_items(state, vec![row])
        .await?
        .into_iter()
        .next()
        .ok_or_else(not_found)
}

pub async fn list(
    state: &AppState,
    query: AccountListQuery,
) -> Result<TeacherListResponse, ApiError> {
    let (page, per_page) = paging(query.page, query.per_page);
    let q = search_term(query.q);
    let scope = status_scope(query.status);
    let counts = users::account_counts(&state.pool, Role::Teacher, None, q.as_deref()).await?;
    let total = match scope {
        StatusScope::Active => counts.active,
        StatusScope::Inactive => counts.inactive,
        StatusScope::All => counts.active + counts.inactive,
    };
    let rows = users::select_accounts(
        &state.pool,
        AccountQuery {
            role: Role::Teacher,
            scope,
            class_id: None,
            q: q.as_deref(),
            id: None,
            limit: i64::from(per_page),
            offset: i64::from((page - 1) * per_page),
        },
    )
    .await?;
    Ok(TeacherListResponse {
        items: to_items(state, rows).await?,
        meta: PageMeta {
            page,
            per_page,
            total,
        },
        count_active: counts.active,
        count_inactive: counts.inactive,
    })
}

pub async fn get(state: &AppState, id: Uuid) -> Result<TeacherDetail, ApiError> {
    let item = item(state, id).await?;
    let active_rooms_detail = rooms::active_for_teacher(&state.pool, id)
        .await?
        .into_iter()
        .map(|r| ActiveRoomSummary {
            id: r.id,
            title: r.title,
            code: r.code,
            submitted: r.submitted,
            expected: r.expected,
        })
        .collect();
    Ok(TeacherDetail {
        item,
        active_rooms_detail,
    })
}

pub async fn create(
    state: &AppState,
    actor: Uuid,
    body: CreateTeacherRequest,
) -> Result<TeacherItem, ApiError> {
    let full_name = body.full_name.trim().to_owned();
    let username = body.username.trim().to_owned();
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
            role: Role::Teacher,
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
        "teacher.created",
        "user",
        id,
        json!({ "username": username, "full_name": full_name }),
    )
    .await?;
    tx.commit().await?;
    item(state, id).await
}

pub async fn update(
    state: &AppState,
    actor: Uuid,
    id: Uuid,
    body: UpdateTeacherRequest,
) -> Result<TeacherItem, ApiError> {
    let current = users::find_account(&state.pool, Role::Teacher, id)
        .await?
        .ok_or_else(not_found)?;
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
        "teacher.updated",
        "user",
        id,
        json!({ "from": { "username": current.username, "full_name": current.full_name },
                "to": { "username": username, "full_name": full_name } }),
    )
    .await?;
    tx.commit().await?;
    // The session cache carries username/full_name; refresh it.
    state.sessions.invalidate_user(id).await;
    item(state, id).await
}

pub async fn reset_password(
    state: &AppState,
    actor: Uuid,
    id: Uuid,
    password: &str,
) -> Result<(), ApiError> {
    reset_password_for(state, actor, Role::Teacher, id, password).await
}

/// Deactivation (FR-47, 6.10): with `close_active_rooms` every active room
/// of the teacher is closed through `finalize_attempt` in the same
/// transaction; without it the call is refused while rooms are active.
pub async fn deactivate(
    state: &AppState,
    actor: Uuid,
    id: Uuid,
    close_active_rooms: bool,
) -> Result<DeactivateTeacherResponse, ApiError> {
    if id == actor {
        return Err(ApiError::new(ErrorCode::CannotModifySelf));
    }
    let current = users::find_account(&state.pool, Role::Teacher, id)
        .await?
        .ok_or_else(not_found)?;
    let active = rooms::active_for_teacher(&state.pool, id).await?;
    if !active.is_empty() && !close_active_rooms {
        return Err(ApiError::with_message(
            ErrorCode::TeacherHasActiveRooms,
            format!(
                "Guru ini masih punya {} room aktif. Room tersebut akan ditutup dan jawaban siswa dikirim. Lanjutkan?",
                active.len()
            ),
        ));
    }

    let now = now();
    let mut tx = state.pool.begin().await?;
    let mut closed_rooms = 0i64;
    let mut pending = 0u64;
    for room in &active {
        let outcome =
            attempts::close_room(&mut tx, room.id, Some(actor), "teacher_deactivated", now).await?;
        pending += outcome.pending;
        closed_rooms += 1;
    }
    users::set_status(&mut *tx, id, AccountStatus::Inactive).await?;
    let removed = sessions::delete_for_user(&mut *tx, id).await?;
    record(
        &mut *tx,
        actor,
        "teacher.deactivated",
        "user",
        id,
        json!({ "username": current.username, "closed_rooms": closed_rooms, "sessions_removed": removed }),
    )
    .await?;
    tx.commit().await?;
    if pending > 0 {
        attempts::spawn_finalize_closed_rooms(state);
    }
    for room in &active {
        crate::services::monitor::publish_room_closed(state, room.id, &room.code, now);
    }
    state.sessions.invalidate_user(id).await;

    Ok(DeactivateTeacherResponse {
        teacher: item(state, id).await?,
        closed_rooms,
    })
}

pub async fn activate(state: &AppState, actor: Uuid, id: Uuid) -> Result<TeacherItem, ApiError> {
    let current = users::find_account(&state.pool, Role::Teacher, id)
        .await?
        .ok_or_else(not_found)?;
    if current.status != AccountStatus::Active {
        let mut tx = state.pool.begin().await?;
        users::set_status(&mut *tx, id, AccountStatus::Active).await?;
        record(
            &mut *tx,
            actor,
            "teacher.activated",
            "user",
            id,
            json!({ "username": current.username }),
        )
        .await?;
        tx.commit().await?;
    }
    item(state, id).await
}
