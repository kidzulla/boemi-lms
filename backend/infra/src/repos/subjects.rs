//! `subjects` table (FR-42, ADR-13).

use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use super::classes::{ArchiveScope, StatusCounts, like_pattern};

#[derive(Debug, Clone)]
pub struct SubjectRow {
    pub id: Uuid,
    pub name: String,
    pub archived_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
    pub teachers: i64,
    pub classes_assigned: i64,
    pub rooms: i64,
    pub in_use: bool,
}

pub async fn select(
    exec: impl PgExecutor<'_>,
    scope: ArchiveScope,
    q: Option<&str>,
    id: Option<Uuid>,
    limit: i64,
    offset: i64,
) -> Result<Vec<SubjectRow>, sqlx::Error> {
    let pattern = q.map(like_pattern);
    let scope = match scope {
        ArchiveScope::Active => 0,
        ArchiveScope::Archived => 1,
        ArchiveScope::All => 2,
    };
    sqlx::query_as!(
        SubjectRow,
        r#"SELECT s.id, s.name, s.archived_at, s.created_at,
             (SELECT count(DISTINCT ta.teacher_id) FROM teaching_assignments ta
               JOIN users u ON u.id = ta.teacher_id AND u.status = 'active'
               WHERE ta.subject_id = s.id) AS "teachers!",
             (SELECT count(DISTINCT ta.class_id) FROM teaching_assignments ta
               JOIN classes c ON c.id = ta.class_id AND c.archived_at IS NULL
               WHERE ta.subject_id = s.id) AS "classes_assigned!",
             (SELECT count(*) FROM rooms r WHERE r.subject_id = s.id) AS "rooms!",
             (EXISTS (SELECT 1 FROM teaching_assignments ta WHERE ta.subject_id = s.id)
              OR EXISTS (SELECT 1 FROM rooms r WHERE r.subject_id = s.id)) AS "in_use!"
           FROM subjects s
           WHERE ($1::int = 2 OR ($1::int = 0 AND s.archived_at IS NULL) OR ($1::int = 1 AND s.archived_at IS NOT NULL))
             AND ($2::text IS NULL OR s.name ILIKE $2 ESCAPE '\')
             AND ($3::uuid IS NULL OR s.id = $3)
           ORDER BY s.name ASC
           LIMIT $4 OFFSET $5"#,
        scope,
        pattern.as_deref(),
        id,
        limit,
        offset,
    )
    .fetch_all(exec)
    .await
}

pub async fn find_row(
    exec: impl PgExecutor<'_>,
    id: Uuid,
) -> Result<Option<SubjectRow>, sqlx::Error> {
    let rows = select(exec, ArchiveScope::All, None, Some(id), 1, 0).await?;
    Ok(rows.into_iter().next())
}

pub async fn status_counts(
    exec: impl PgExecutor<'_>,
    q: Option<&str>,
) -> Result<StatusCounts, sqlx::Error> {
    let pattern = q.map(like_pattern);
    let row = sqlx::query!(
        r#"SELECT count(*) FILTER (WHERE archived_at IS NULL) AS "active!",
                  count(*) FILTER (WHERE archived_at IS NOT NULL) AS "archived!"
           FROM subjects
           WHERE ($1::text IS NULL OR name ILIKE $1 ESCAPE '\')"#,
        pattern.as_deref(),
    )
    .fetch_one(exec)
    .await?;
    Ok(StatusCounts {
        active: row.active,
        archived: row.archived,
    })
}

pub async fn count_active(exec: impl PgExecutor<'_>) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(r#"SELECT count(*) AS "n!" FROM subjects WHERE archived_at IS NULL"#)
        .fetch_one(exec)
        .await
}

#[derive(Debug, Clone)]
pub struct SubjectRef {
    pub id: Uuid,
    pub name: String,
    pub archived_at: Option<OffsetDateTime>,
}

pub async fn find_by_name(
    exec: impl PgExecutor<'_>,
    name: &str,
) -> Result<Option<SubjectRef>, sqlx::Error> {
    sqlx::query_as!(
        SubjectRef,
        "SELECT id, name, archived_at FROM subjects WHERE lower(name) = lower($1)",
        name,
    )
    .fetch_optional(exec)
    .await
}

pub async fn find_ref(
    exec: impl PgExecutor<'_>,
    id: Uuid,
) -> Result<Option<SubjectRef>, sqlx::Error> {
    sqlx::query_as!(
        SubjectRef,
        "SELECT id, name, archived_at FROM subjects WHERE id = $1",
        id
    )
    .fetch_optional(exec)
    .await
}

pub async fn insert(exec: impl PgExecutor<'_>, id: Uuid, name: &str) -> Result<(), sqlx::Error> {
    sqlx::query!("INSERT INTO subjects (id, name) VALUES ($1, $2)", id, name)
        .execute(exec)
        .await?;
    Ok(())
}

pub async fn update(exec: impl PgExecutor<'_>, id: Uuid, name: &str) -> Result<(), sqlx::Error> {
    sqlx::query!("UPDATE subjects SET name = $2 WHERE id = $1", id, name)
        .execute(exec)
        .await?;
    Ok(())
}

pub async fn set_archived(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    archived_at: Option<OffsetDateTime>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE subjects SET archived_at = $2 WHERE id = $1",
        id,
        archived_at
    )
    .execute(exec)
    .await?;
    Ok(())
}

pub async fn delete(exec: impl PgExecutor<'_>, id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query!("DELETE FROM subjects WHERE id = $1", id)
        .execute(exec)
        .await?;
    Ok(())
}
