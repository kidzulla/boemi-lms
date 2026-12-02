//! `teaching_assignments` (FR-42): which teacher teaches which subject in
//! which class. Rooms in S3 are limited to these pairs.

use sqlx::PgExecutor;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Assignment {
    pub class_id: Uuid,
    pub teacher_id: Uuid,
}

pub async fn list_for_subject(
    exec: impl PgExecutor<'_>,
    subject_id: Uuid,
) -> Result<Vec<Assignment>, sqlx::Error> {
    sqlx::query_as!(
        Assignment,
        "SELECT class_id, teacher_id FROM teaching_assignments WHERE subject_id = $1",
        subject_id
    )
    .fetch_all(exec)
    .await
}

pub async fn delete_for_subject(
    exec: impl PgExecutor<'_>,
    subject_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM teaching_assignments WHERE subject_id = $1",
        subject_id
    )
    .execute(exec)
    .await?;
    Ok(())
}

pub async fn insert(
    exec: impl PgExecutor<'_>,
    teacher_id: Uuid,
    subject_id: Uuid,
    class_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"INSERT INTO teaching_assignments (teacher_id, subject_id, class_id)
           VALUES ($1, $2, $3) ON CONFLICT DO NOTHING"#,
        teacher_id,
        subject_id,
        class_id
    )
    .execute(exec)
    .await?;
    Ok(())
}

/// One row per (teacher, subject, class) for the "Mengampu" column, limited
/// to active subjects and classes, ordered by subject then class.
#[derive(Debug, Clone)]
pub struct TeachingRow {
    pub teacher_id: Uuid,
    pub subject_name: String,
    pub class_name: String,
}

pub async fn summary_for_teachers(
    exec: impl PgExecutor<'_>,
    teacher_ids: &[Uuid],
) -> Result<Vec<TeachingRow>, sqlx::Error> {
    sqlx::query_as!(
        TeachingRow,
        r#"SELECT ta.teacher_id, s.name AS subject_name, c.name AS class_name
           FROM teaching_assignments ta
           JOIN subjects s ON s.id = ta.subject_id AND s.archived_at IS NULL
           JOIN classes c ON c.id = ta.class_id AND c.archived_at IS NULL
           WHERE ta.teacher_id = ANY($1)
           ORDER BY s.name, c.academic_year DESC, c.name"#,
        teacher_ids
    )
    .fetch_all(exec)
    .await
}

/// Subject/class pairs a teacher may create rooms for (S3), limited to
/// active subjects and classes.
#[derive(Debug, Clone)]
pub struct TeacherAssignmentRow {
    pub subject_id: Uuid,
    pub subject_name: String,
    pub class_id: Uuid,
    pub class_name: String,
    pub academic_year: String,
}

pub async fn for_teacher(
    exec: impl PgExecutor<'_>,
    teacher_id: Uuid,
) -> Result<Vec<TeacherAssignmentRow>, sqlx::Error> {
    sqlx::query_as!(
        TeacherAssignmentRow,
        r#"SELECT ta.subject_id, s.name AS subject_name, ta.class_id, c.name AS class_name,
                  c.academic_year
           FROM teaching_assignments ta
           JOIN subjects s ON s.id = ta.subject_id AND s.archived_at IS NULL
           JOIN classes c ON c.id = ta.class_id AND c.archived_at IS NULL
           WHERE ta.teacher_id = $1
           ORDER BY s.name, c.academic_year DESC, c.name"#,
        teacher_id
    )
    .fetch_all(exec)
    .await
}
