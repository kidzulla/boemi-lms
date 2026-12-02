//! `questions` + `question_options` (FR-11–FR-13). Options are replaced as a
//! whole when a question is edited; rows only change while the room is a
//! draft, so no attempt can reference them yet.

use sqlx::PgExecutor;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct QuestionRow {
    pub id: Uuid,
    pub room_id: Uuid,
    pub position: i32,
    pub body: String,
    pub image_key: Option<String>,
}

/// Carries `is_correct`: only ever mapped into the teacher DTO.
#[derive(Debug, Clone)]
pub struct OptionRow {
    pub id: Uuid,
    pub question_id: Uuid,
    pub position: i32,
    pub body: Option<String>,
    pub image_key: Option<String>,
    pub is_correct: bool,
}

#[derive(Debug, Clone)]
pub struct NewQuestion<'a> {
    pub id: Uuid,
    pub room_id: Uuid,
    pub position: i32,
    pub body: &'a str,
    pub image_key: Option<&'a str>,
}

#[derive(Debug, Clone)]
pub struct NewOption<'a> {
    pub id: Uuid,
    pub question_id: Uuid,
    pub position: i32,
    pub body: Option<&'a str>,
    pub image_key: Option<&'a str>,
    pub is_correct: bool,
}

pub async fn list_for_room(
    exec: impl PgExecutor<'_>,
    room_id: Uuid,
) -> Result<Vec<QuestionRow>, sqlx::Error> {
    sqlx::query_as!(
        QuestionRow,
        "SELECT id, room_id, position, body, image_key FROM questions WHERE room_id = $1 ORDER BY position",
        room_id
    )
    .fetch_all(exec)
    .await
}

pub async fn options_for_room(
    exec: impl PgExecutor<'_>,
    room_id: Uuid,
) -> Result<Vec<OptionRow>, sqlx::Error> {
    sqlx::query_as!(
        OptionRow,
        r#"SELECT o.id, o.question_id, o.position, o.body, o.image_key, o.is_correct
           FROM question_options o
           JOIN questions q ON q.id = o.question_id
           WHERE q.room_id = $1
           ORDER BY q.position, o.position"#,
        room_id
    )
    .fetch_all(exec)
    .await
}

pub async fn find(
    exec: impl PgExecutor<'_>,
    room_id: Uuid,
    id: Uuid,
) -> Result<Option<QuestionRow>, sqlx::Error> {
    sqlx::query_as!(
        QuestionRow,
        "SELECT id, room_id, position, body, image_key FROM questions WHERE room_id = $1 AND id = $2",
        room_id,
        id
    )
    .fetch_optional(exec)
    .await
}

pub async fn options_for_question(
    exec: impl PgExecutor<'_>,
    question_id: Uuid,
) -> Result<Vec<OptionRow>, sqlx::Error> {
    sqlx::query_as!(
        OptionRow,
        r#"SELECT id, question_id, position, body, image_key, is_correct
           FROM question_options WHERE question_id = $1 ORDER BY position"#,
        question_id
    )
    .fetch_all(exec)
    .await
}

/// Per-question counts for the activation check (FR-06), in position order.
#[derive(Debug, Clone)]
pub struct ReadinessRow {
    pub id: Uuid,
    pub position: i32,
    pub option_count: i64,
    pub correct_count: i64,
}

pub async fn readiness_for_room(
    exec: impl PgExecutor<'_>,
    room_id: Uuid,
) -> Result<Vec<ReadinessRow>, sqlx::Error> {
    sqlx::query_as!(
        ReadinessRow,
        r#"SELECT q.id, q.position,
             count(o.id) AS "option_count!",
             count(o.id) FILTER (WHERE o.is_correct) AS "correct_count!"
           FROM questions q
           LEFT JOIN question_options o ON o.question_id = q.id
           WHERE q.room_id = $1
           GROUP BY q.id, q.position
           ORDER BY q.position"#,
        room_id
    )
    .fetch_all(exec)
    .await
}

pub async fn ids_for_room(
    exec: impl PgExecutor<'_>,
    room_id: Uuid,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT id FROM questions WHERE room_id = $1 ORDER BY position",
        room_id
    )
    .fetch_all(exec)
    .await
}

pub async fn count(exec: impl PgExecutor<'_>, room_id: Uuid) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM questions WHERE room_id = $1"#,
        room_id
    )
    .fetch_one(exec)
    .await
}

pub async fn insert(exec: impl PgExecutor<'_>, q: &NewQuestion<'_>) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO questions (id, room_id, position, body, image_key) VALUES ($1, $2, $3, $4, $5)",
        q.id,
        q.room_id,
        q.position,
        q.body,
        q.image_key
    )
    .execute(exec)
    .await?;
    Ok(())
}

pub async fn update(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    body: &str,
    image_key: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE questions SET body = $2, image_key = $3 WHERE id = $1",
        id,
        body,
        image_key
    )
    .execute(exec)
    .await?;
    Ok(())
}

pub async fn delete_options(
    exec: impl PgExecutor<'_>,
    question_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM question_options WHERE question_id = $1",
        question_id
    )
    .execute(exec)
    .await?;
    Ok(())
}

pub async fn insert_option(
    exec: impl PgExecutor<'_>,
    o: &NewOption<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"INSERT INTO question_options (id, question_id, position, body, image_key, is_correct)
           VALUES ($1, $2, $3, $4, $5, $6)"#,
        o.id,
        o.question_id,
        o.position,
        o.body,
        o.image_key,
        o.is_correct
    )
    .execute(exec)
    .await?;
    Ok(())
}

pub async fn delete(exec: impl PgExecutor<'_>, id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query!("DELETE FROM questions WHERE id = $1", id)
        .execute(exec)
        .await?;
    Ok(())
}

/// Closes gaps so positions are 1..n again (unique index is deferred, so one
/// statement inside a transaction is enough).
pub async fn renumber(exec: impl PgExecutor<'_>, room_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"UPDATE questions q SET position = s.rn
           FROM (SELECT id, row_number() OVER (ORDER BY position) AS rn
                 FROM questions WHERE room_id = $1) s
           WHERE q.id = s.id AND q.position <> s.rn"#,
        room_id
    )
    .execute(exec)
    .await?;
    Ok(())
}

/// Sets `position` to the index of each id in `ids` (1-based).
pub async fn reorder(
    exec: impl PgExecutor<'_>,
    room_id: Uuid,
    ids: &[Uuid],
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"UPDATE questions q SET position = s.pos
           FROM unnest($2::uuid[]) WITH ORDINALITY AS s(id, pos)
           WHERE q.id = s.id AND q.room_id = $1"#,
        room_id,
        ids
    )
    .execute(exec)
    .await?;
    Ok(())
}
