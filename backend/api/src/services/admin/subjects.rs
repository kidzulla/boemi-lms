//! Subjects (FR-42, ADR-13); same rules as classes without the year.

use boemi_domain::{
    ErrorCode,
    admin::{normalize_name, validate_subject_name},
};
use boemi_infra::repos::{
    classes,
    subjects::{self, SubjectRow},
};
use serde_json::json;
use uuid::Uuid;

use super::{classes::scope, not_found, now, record};
use crate::{
    error::ApiError,
    routes::admin::{
        ArchiveListQuery, PageMeta, paging, search_term,
        subjects::{CreateSubjectRequest, SubjectItem, SubjectListResponse, UpdateSubjectRequest},
    },
    state::AppState,
};
use boemi_infra::repos::classes::ArchiveScope;

pub const IN_USE_MESSAGE: &str =
    "Mata pelajaran ini sudah dipakai. Arsipkan saja supaya riwayat nilai tetap aman.";

fn to_item(row: SubjectRow, classes_total: i64) -> SubjectItem {
    SubjectItem {
        id: row.id,
        name: row.name,
        archived_at: row.archived_at,
        created_at: row.created_at,
        teachers: row.teachers,
        classes_assigned: row.classes_assigned,
        classes_total,
        rooms: row.rooms,
        in_use: row.in_use,
    }
}

pub async fn list(
    state: &AppState,
    query: ArchiveListQuery,
) -> Result<SubjectListResponse, ApiError> {
    let (page, per_page) = paging(query.page, query.per_page);
    let q = search_term(query.q);
    let scope = scope(query.status);
    let counts = subjects::status_counts(&state.pool, q.as_deref()).await?;
    let total = match scope {
        ArchiveScope::Active => counts.active,
        ArchiveScope::Archived => counts.archived,
        ArchiveScope::All => counts.active + counts.archived,
    };
    let rows = subjects::select(
        &state.pool,
        scope,
        q.as_deref(),
        None,
        i64::from(per_page),
        i64::from((page - 1) * per_page),
    )
    .await?;
    let classes_total = classes::count_active(&state.pool).await?;
    Ok(SubjectListResponse {
        items: rows
            .into_iter()
            .map(|r| to_item(r, classes_total))
            .collect(),
        meta: PageMeta {
            page,
            per_page,
            total,
        },
        count_active: counts.active,
        count_archived: counts.archived,
    })
}

pub async fn get(state: &AppState, id: Uuid) -> Result<SubjectItem, ApiError> {
    let row = subjects::find_row(&state.pool, id)
        .await?
        .ok_or_else(not_found)?;
    let classes_total = classes::count_active(&state.pool).await?;
    Ok(to_item(row, classes_total))
}

async fn check_name_conflict(
    state: &AppState,
    name: &str,
    exclude: Option<Uuid>,
) -> Result<(), ApiError> {
    let Some(existing) = subjects::find_by_name(&state.pool, name).await? else {
        return Ok(());
    };
    if Some(existing.id) == exclude {
        return Ok(());
    }
    if existing.archived_at.is_some() {
        return Err(ApiError::name_in_archive(
            format!("{} sudah ada di arsip", existing.name),
            existing.id,
        ));
    }
    Err(ApiError::field(
        "name",
        format!("Mata pelajaran {} sudah ada.", existing.name),
    ))
}

fn map_insert_error(err: sqlx::Error, name: &str) -> ApiError {
    match &err {
        sqlx::Error::Database(db)
            if matches!(
                db.constraint(),
                Some("subjects_name_ci" | "subjects_name_key")
            ) =>
        {
            ApiError::field("name", format!("Mata pelajaran {name} sudah ada."))
        }
        _ => err.into(),
    }
}

pub async fn create(
    state: &AppState,
    actor: Uuid,
    body: CreateSubjectRequest,
) -> Result<SubjectItem, ApiError> {
    let name = normalize_name(&body.name);
    validate_subject_name(&name).map_err(|m| ApiError::field("name", m))?;
    check_name_conflict(state, &name, None).await?;

    let id = Uuid::now_v7();
    let mut tx = state.pool.begin().await?;
    subjects::insert(&mut *tx, id, &name)
        .await
        .map_err(|e| map_insert_error(e, &name))?;
    record(
        &mut *tx,
        actor,
        "subject.created",
        "subject",
        id,
        json!({ "name": name }),
    )
    .await?;
    tx.commit().await?;
    get(state, id).await
}

pub async fn update(
    state: &AppState,
    actor: Uuid,
    id: Uuid,
    body: UpdateSubjectRequest,
) -> Result<SubjectItem, ApiError> {
    let current = subjects::find_ref(&state.pool, id)
        .await?
        .ok_or_else(not_found)?;
    let name = body
        .name
        .as_deref()
        .map(normalize_name)
        .unwrap_or_else(|| current.name.clone());
    validate_subject_name(&name).map_err(|m| ApiError::field("name", m))?;
    check_name_conflict(state, &name, Some(id)).await?;

    let mut tx = state.pool.begin().await?;
    subjects::update(&mut *tx, id, &name)
        .await
        .map_err(|e| map_insert_error(e, &name))?;
    record(
        &mut *tx,
        actor,
        "subject.updated",
        "subject",
        id,
        json!({ "from": current.name, "to": name }),
    )
    .await?;
    tx.commit().await?;
    get(state, id).await
}

pub async fn delete(state: &AppState, actor: Uuid, id: Uuid) -> Result<(), ApiError> {
    let row = subjects::find_row(&state.pool, id)
        .await?
        .ok_or_else(not_found)?;
    if row.in_use {
        return Err(ApiError::with_message(ErrorCode::InUse, IN_USE_MESSAGE));
    }
    let mut tx = state.pool.begin().await?;
    subjects::delete(&mut *tx, id).await.map_err(|e| match &e {
        sqlx::Error::Database(db) if db.is_foreign_key_violation() => {
            ApiError::with_message(ErrorCode::InUse, IN_USE_MESSAGE)
        }
        _ => e.into(),
    })?;
    record(
        &mut *tx,
        actor,
        "subject.deleted",
        "subject",
        id,
        json!({ "name": row.name }),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn set_archived(
    state: &AppState,
    actor: Uuid,
    id: Uuid,
    archived: bool,
) -> Result<SubjectItem, ApiError> {
    let current = subjects::find_ref(&state.pool, id)
        .await?
        .ok_or_else(not_found)?;
    if current.archived_at.is_some() == archived {
        return get(state, id).await;
    }
    if !archived {
        check_name_conflict(state, &current.name, Some(id)).await?;
    }
    let mut tx = state.pool.begin().await?;
    subjects::set_archived(&mut *tx, id, archived.then(now)).await?;
    record(
        &mut *tx,
        actor,
        if archived {
            "subject.archived"
        } else {
            "subject.restored"
        },
        "subject",
        id,
        json!({ "name": current.name }),
    )
    .await?;
    tx.commit().await?;
    get(state, id).await
}
