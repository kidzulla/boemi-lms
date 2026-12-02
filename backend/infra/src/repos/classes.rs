//! `classes` table (FR-42, ADR-13) with the per-row counts the admin table
//! shows. One SELECT serves list and detail.

use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

/// Filter on `archived_at`: 0 = active, 1 = archived, 2 = all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveScope {
    Active,
    Archived,
    All,
}

impl ArchiveScope {
    fn code(self) -> i32 {
        match self {
            Self::Active => 0,
            Self::Archived => 1,
            Self::All => 2,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ClassRow {
    pub id: Uuid,
    pub name: String,
    pub academic_year: String,
    pub archived_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
    pub active_students: i64,
    pub subjects_assigned: i64,
    pub rooms: i64,
    pub in_use: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct StatusCounts {
    pub active: i64,
    pub archived: i64,
}

/// Escapes `%`, `_` and `\` so a search term is matched literally by ILIKE.
pub(crate) fn like_pattern(term: &str) -> String {
    let mut out = String::with_capacity(term.len() + 2);
    out.push('%');
    for c in term.chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('%');
    out
}

pub async fn select(
    exec: impl PgExecutor<'_>,
    scope: ArchiveScope,
    q: Option<&str>,
    id: Option<Uuid>,
    limit: i64,
    offset: i64,
) -> Result<Vec<ClassRow>, sqlx::Error> {
    let pattern = q.map(like_pattern);
    sqlx::query_as!(
        ClassRow,
        r#"SELECT c.id, c.name, c.academic_year, c.archived_at, c.created_at,
             (SELECT count(*) FROM users u
               WHERE u.class_id = c.id AND u.role = 'student' AND u.status = 'active') AS "active_students!",
             (SELECT count(DISTINCT ta.subject_id) FROM teaching_assignments ta
               JOIN subjects s ON s.id = ta.subject_id AND s.archived_at IS NULL
               WHERE ta.class_id = c.id) AS "subjects_assigned!",
             (SELECT count(*) FROM room_target_classes rtc WHERE rtc.class_id = c.id) AS "rooms!",
             (EXISTS (SELECT 1 FROM users u WHERE u.class_id = c.id)
              OR EXISTS (SELECT 1 FROM teaching_assignments ta WHERE ta.class_id = c.id)
              OR EXISTS (SELECT 1 FROM room_target_classes rtc WHERE rtc.class_id = c.id)
              OR EXISTS (SELECT 1 FROM attempts a WHERE a.class_id_snapshot = c.id)) AS "in_use!"
           FROM classes c
           WHERE ($1::int = 2 OR ($1::int = 0 AND c.archived_at IS NULL) OR ($1::int = 1 AND c.archived_at IS NOT NULL))
             AND ($2::text IS NULL OR c.name ILIKE $2 ESCAPE '\')
             AND ($3::uuid IS NULL OR c.id = $3)
           ORDER BY c.academic_year DESC, c.name ASC
           LIMIT $4 OFFSET $5"#,
        scope.code(),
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
) -> Result<Option<ClassRow>, sqlx::Error> {
    let rows = select(exec, ArchiveScope::All, None, Some(id), 1, 0).await?;
    Ok(rows.into_iter().next())
}

/// Active and archived counts for the chips, honouring the search term.
pub async fn status_counts(
    exec: impl PgExecutor<'_>,
    q: Option<&str>,
) -> Result<StatusCounts, sqlx::Error> {
    let pattern = q.map(like_pattern);
    let row = sqlx::query!(
        r#"SELECT count(*) FILTER (WHERE archived_at IS NULL) AS "active!",
                  count(*) FILTER (WHERE archived_at IS NOT NULL) AS "archived!"
           FROM classes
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
    sqlx::query_scalar!(r#"SELECT count(*) AS "n!" FROM classes WHERE archived_at IS NULL"#)
        .fetch_one(exec)
        .await
}

/// Active classes that have no teaching assignment at all (dashboard checklist).
pub async fn count_without_assignment(exec: impl PgExecutor<'_>) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM classes c
           WHERE c.archived_at IS NULL
             AND NOT EXISTS (SELECT 1 FROM teaching_assignments ta WHERE ta.class_id = c.id)"#
    )
    .fetch_one(exec)
    .await
}

#[derive(Debug, Clone)]
pub struct ClassRef {
    pub id: Uuid,
    pub name: String,
    pub academic_year: String,
    pub archived_at: Option<OffsetDateTime>,
}

/// Case-insensitive lookup by name within one academic year.
pub async fn find_by_name(
    exec: impl PgExecutor<'_>,
    academic_year: &str,
    name: &str,
) -> Result<Option<ClassRef>, sqlx::Error> {
    sqlx::query_as!(
        ClassRef,
        r#"SELECT id, name, academic_year, archived_at FROM classes
           WHERE academic_year = $1 AND lower(name) = lower($2)"#,
        academic_year,
        name,
    )
    .fetch_optional(exec)
    .await
}

pub async fn find_ref(
    exec: impl PgExecutor<'_>,
    id: Uuid,
) -> Result<Option<ClassRef>, sqlx::Error> {
    sqlx::query_as!(
        ClassRef,
        "SELECT id, name, academic_year, archived_at FROM classes WHERE id = $1",
        id
    )
    .fetch_optional(exec)
    .await
}

/// Which of `ids` are existing, non-archived classes (bulk import/update).
pub async fn active_ids(exec: impl PgExecutor<'_>, ids: &[Uuid]) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT id FROM classes WHERE id = ANY($1) AND archived_at IS NULL",
        ids
    )
    .fetch_all(exec)
    .await
}

/// All active classes, ordered for the teaching-assignment grid.
pub async fn list_active_refs(exec: impl PgExecutor<'_>) -> Result<Vec<ClassRef>, sqlx::Error> {
    sqlx::query_as!(
        ClassRef,
        r#"SELECT id, name, academic_year, archived_at FROM classes
           WHERE archived_at IS NULL ORDER BY academic_year DESC, name ASC"#
    )
    .fetch_all(exec)
    .await
}

pub async fn insert(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    name: &str,
    academic_year: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO classes (id, name, academic_year) VALUES ($1, $2, $3)",
        id,
        name,
        academic_year
    )
    .execute(exec)
    .await?;
    Ok(())
}

pub async fn update(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    name: &str,
    academic_year: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE classes SET name = $2, academic_year = $3 WHERE id = $1",
        id,
        name,
        academic_year
    )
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
        "UPDATE classes SET archived_at = $2 WHERE id = $1",
        id,
        archived_at
    )
    .execute(exec)
    .await?;
    Ok(())
}

pub async fn delete(exec: impl PgExecutor<'_>, id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query!("DELETE FROM classes WHERE id = $1", id)
        .execute(exec)
        .await?;
    Ok(())
}
