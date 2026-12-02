//! `images` table (S3): every file produced by the compression pipeline, so a
//! question or option may only reference a key that really came from
//! `POST /uploads/images`.

use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ImageRow {
    pub key: String,
    pub kind: String,
    pub thumb_key: String,
    pub width: i32,
    pub height: i32,
    pub bytes: i32,
    pub uploaded_by: Uuid,
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Clone)]
pub struct NewImage<'a> {
    pub key: &'a str,
    pub kind: &'a str,
    pub thumb_key: &'a str,
    pub width: i32,
    pub height: i32,
    pub bytes: i32,
    pub uploaded_by: Uuid,
}

/// Idempotent: the key is a content hash, so re-uploading the same picture
/// keeps the first row.
pub async fn insert(exec: impl PgExecutor<'_>, image: &NewImage<'_>) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"INSERT INTO images (key, kind, thumb_key, width, height, bytes, uploaded_by)
           VALUES ($1, $2, $3, $4, $5, $6, $7)
           ON CONFLICT (key) DO NOTHING"#,
        image.key,
        image.kind,
        image.thumb_key,
        image.width,
        image.height,
        image.bytes,
        image.uploaded_by
    )
    .execute(exec)
    .await?;
    Ok(())
}

pub async fn find(exec: impl PgExecutor<'_>, key: &str) -> Result<Option<ImageRow>, sqlx::Error> {
    sqlx::query_as!(
        ImageRow,
        r#"SELECT key, kind, thumb_key, width, height, bytes, uploaded_by, created_at
           FROM images WHERE key = $1"#,
        key
    )
    .fetch_optional(exec)
    .await
}

/// Keys from `keys` that exist with the given kind.
pub async fn existing_keys(
    exec: impl PgExecutor<'_>,
    kind: &str,
    keys: &[String],
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT key FROM images WHERE kind = $1 AND key = ANY($2)",
        kind,
        keys
    )
    .fetch_all(exec)
    .await
}
