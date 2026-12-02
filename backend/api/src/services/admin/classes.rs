//! Classes (FR-42, ADR-13): create, rename, archive/restore, delete only
//! when never used. Names are compared case-insensitively after trimming.

use boemi_domain::{
    ErrorCode,
    admin::{ClassInput, normalize_name, validate_class},
};
use boemi_infra::repos::{
    classes::{self, ArchiveScope, ClassRow},
    subjects,
};
use serde_json::json;
use uuid::Uuid;

use super::{not_found, now, record};
use crate::{
    error::ApiError,
    routes::admin::{
        ArchiveFilter, ArchiveListQuery, PageMeta,
        classes::{ClassItem, ClassListResponse, CreateClassRequest, UpdateClassRequest},
        paging, search_term,
    },
    state::AppState,
};

pub(crate) fn scope(filter: Option<ArchiveFilter>) -> ArchiveScope {
    match filter.unwrap_or_default() {
        ArchiveFilter::Active => ArchiveScope::Active,
        ArchiveFilter::Archived => ArchiveScope::Archived,
        ArchiveFilter::All => ArchiveScope::All,
    }
}

fn to_item(row: ClassRow, subjects_total: i64) -> ClassItem {
    ClassItem {
        id: row.id,
        name: row.name,
        academic_year: row.academic_year,
        archived_at: row.archived_at,
        created_at: row.created_at,
        active_students: row.active_students,
        subjects_assigned: row.subjects_assigned,
        subjects_total,
        rooms: row.rooms,
        in_use: row.in_use,
    }
}

pub async fn list(
    state: &AppState,
    query: ArchiveListQuery,
) -> Result<ClassListResponse, ApiError> {
    let (page, per_page) = paging(query.page, query.per_page);
    let q = search_term(query.q);
    let scope = scope(query.status);
    let counts = classes::status_counts(&state.pool, q.as_deref()).await?;
    let total = match scope {
        ArchiveScope::Active => counts.active,
        ArchiveScope::Archived => counts.archived,
        ArchiveScope::All => counts.active + counts.archived,
    };
    let rows = classes::select(
        &state.pool,
        scope,
        q.as_deref(),
        None,
        i64::from(per_page),
        i64::from((page - 1) * per_page),
    )
    .await?;
    let subjects_total = subjects::count_active(&state.pool).await?;
    Ok(ClassListResponse {
        items: rows
            .into_iter()
            .map(|r| to_item(r, subjects_total))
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

pub async fn get(state: &AppState, id: Uuid) -> Result<ClassItem, ApiError> {
    let row = classes::find_row(&state.pool, id)
        .await?
        .ok_or_else(not_found)?;
    let subjects_total = subjects::count_active(&state.pool).await?;
    Ok(to_item(row, subjects_total))
}

/// Active duplicate → `VALIDATION_ERROR` on `name`; archived duplicate →
/// `NAME_IN_ARCHIVE` with the archived id so the UI can offer "Pulihkan".
async fn check_name_conflict(
    state: &AppState,
    academic_year: &str,
    name: &str,
    exclude: Option<Uuid>,
) -> Result<(), ApiError> {
    let Some(existing) = classes::find_by_name(&state.pool, academic_year, name).await? else {
        return Ok(());
    };
    if Some(existing.id) == exclude {
        return Ok(());
    }
    if existing.archived_at.is_some() {
        return Err(ApiError::name_in_archive(
            format!(
                "Kelas {} ({academic_year}) sudah ada di arsip",
                existing.name
            ),
            existing.id,
        ));
    }
    Err(ApiError::field(
        "name",
        format!("Kelas {name} sudah ada di tahun ajaran {academic_year}."),
    ))
}

fn map_insert_error(err: sqlx::Error, name: &str, academic_year: &str) -> ApiError {
    match &err {
        sqlx::Error::Database(db)
            if matches!(
                db.constraint(),
                Some("classes_year_name_ci" | "classes_academic_year_name_key")
            ) =>
        {
            ApiError::field(
                "name",
                format!("Kelas {name} sudah ada di tahun ajaran {academic_year}."),
            )
        }
        _ => err.into(),
    }
}

pub async fn create(
    state: &AppState,
    actor: Uuid,
    body: CreateClassRequest,
) -> Result<ClassItem, ApiError> {
    let name = normalize_name(&body.name);
    let academic_year = body.academic_year.trim().to_owned();
    validate_class(&ClassInput {
        name: &name,
        academic_year: &academic_year,
    })?;
    check_name_conflict(state, &academic_year, &name, None).await?;

    let id = Uuid::now_v7();
    let mut tx = state.pool.begin().await?;
    classes::insert(&mut *tx, id, &name, &academic_year)
        .await
        .map_err(|e| map_insert_error(e, &name, &academic_year))?;
    record(
        &mut *tx,
        actor,
        "class.created",
        "class",
        id,
        json!({ "name": name, "academic_year": academic_year }),
    )
    .await?;
    tx.commit().await?;
    get(state, id).await
}

pub async fn update(
    state: &AppState,
    actor: Uuid,
    id: Uuid,
    body: UpdateClassRequest,
) -> Result<ClassItem, ApiError> {
    let current = classes::find_ref(&state.pool, id)
        .await?
        .ok_or_else(not_found)?;
    let name = body
        .name
        .as_deref()
        .map(normalize_name)
        .unwrap_or_else(|| current.name.clone());
    let academic_year = body
        .academic_year
        .as_deref()
        .map(|y| y.trim().to_owned())
        .unwrap_or_else(|| current.academic_year.clone());
    validate_class(&ClassInput {
        name: &name,
        academic_year: &academic_year,
    })?;
    check_name_conflict(state, &academic_year, &name, Some(id)).await?;

    let mut tx = state.pool.begin().await?;
    classes::update(&mut *tx, id, &name, &academic_year)
        .await
        .map_err(|e| map_insert_error(e, &name, &academic_year))?;
    record(
        &mut *tx,
        actor,
        "class.updated",
        "class",
        id,
        json!({ "from": { "name": current.name, "academic_year": current.academic_year },
                "to": { "name": name, "academic_year": academic_year } }),
    )
    .await?;
    tx.commit().await?;
    get(state, id).await
}

/// Permanent delete only when nothing references the class (ADR-13).
pub async fn delete(state: &AppState, actor: Uuid, id: Uuid) -> Result<(), ApiError> {
    let row = classes::find_row(&state.pool, id)
        .await?
        .ok_or_else(not_found)?;
    if row.in_use {
        return Err(ApiError::new(ErrorCode::InUse));
    }
    let mut tx = state.pool.begin().await?;
    classes::delete(&mut *tx, id).await.map_err(|e| match &e {
        // A reference created between the check and the delete.
        sqlx::Error::Database(db) if db.is_foreign_key_violation() => {
            ApiError::new(ErrorCode::InUse)
        }
        _ => e.into(),
    })?;
    record(
        &mut *tx,
        actor,
        "class.deleted",
        "class",
        id,
        json!({ "name": row.name, "academic_year": row.academic_year }),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Archive or restore; idempotent. Restoring checks the name is still free
/// among active classes of that year.
pub async fn set_archived(
    state: &AppState,
    actor: Uuid,
    id: Uuid,
    archived: bool,
) -> Result<ClassItem, ApiError> {
    let current = classes::find_ref(&state.pool, id)
        .await?
        .ok_or_else(not_found)?;
    if current.archived_at.is_some() == archived {
        return get(state, id).await;
    }
    if !archived {
        check_name_conflict(state, &current.academic_year, &current.name, Some(id)).await?;
    }
    let mut tx = state.pool.begin().await?;
    classes::set_archived(&mut *tx, id, archived.then(now)).await?;
    record(
        &mut *tx,
        actor,
        if archived {
            "class.archived"
        } else {
            "class.restored"
        },
        "class",
        id,
        json!({ "name": current.name, "academic_year": current.academic_year }),
    )
    .await?;
    tx.commit().await?;
    get(state, id).await
}
