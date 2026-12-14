//! `ai_generation_images` (S20, ADR-26, K16): which rasterized diagrams a
//! generate request produced. An image key is the hash of the picture, so
//! two requests can share one; this table is what tells whether a picture
//! is still wanted once a request's drafts are gone.
//!
//! Storing a diagram and cleaning up both take [`lock`] first, so a cleanup
//! can never delete the files of a picture another request has just made.

use sqlx::PgExecutor;
use uuid::Uuid;

/// Arbitrary constant naming the advisory lock of this table.
const IMAGES_LOCK_KEY: i64 = 0x5155_495A_4149_0002;

/// Serialises storing a diagram and the cleanup until the transaction ends.
pub async fn lock(exec: impl PgExecutor<'_>) -> Result<(), sqlx::Error> {
    sqlx::query!("SELECT pg_advisory_xact_lock($1)", IMAGES_LOCK_KEY)
        .execute(exec)
        .await?;
    Ok(())
}

/// Remembers that `generation_id` made the picture `image_key`. Idempotent:
/// a model may draw the same diagram twice in one request.
pub async fn track(
    exec: impl PgExecutor<'_>,
    generation_id: Uuid,
    image_key: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO ai_generation_images (generation_id, image_key)
         VALUES ($1, $2)
         ON CONFLICT DO NOTHING",
        generation_id,
        image_key,
    )
    .execute(exec)
    .await?;
    Ok(())
}

/// Forgets the pictures of every request that is over and has no drafts left
/// (saved, discarded, expired, failed, or cancelled) and returns their keys.
pub async fn release_finished(exec: impl PgExecutor<'_>) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar!(
        "DELETE FROM ai_generation_images gi
         USING ai_generations g
         WHERE g.id = gi.generation_id
           AND g.drafts IS NULL
           AND g.status NOT IN ('relevance_check', 'awaiting_confirmation', 'generating')
         RETURNING gi.image_key"
    )
    .fetch_all(exec)
    .await
}

/// A picture that was deleted: both of its files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletedImage {
    pub key: String,
    pub thumb_key: String,
}

/// Deletes those of `keys` that nothing refers to any more: no other request,
/// no question, no option. A picture a teacher saved into a room stays.
pub async fn delete_unreferenced(
    exec: impl PgExecutor<'_>,
    keys: &[String],
) -> Result<Vec<DeletedImage>, sqlx::Error> {
    sqlx::query_as!(
        DeletedImage,
        "DELETE FROM images i
         WHERE i.key = ANY($1)
           AND NOT EXISTS (SELECT 1 FROM ai_generation_images gi WHERE gi.image_key = i.key)
           AND NOT EXISTS (SELECT 1 FROM questions q WHERE q.image_key = i.key)
           AND NOT EXISTS (SELECT 1 FROM question_options o WHERE o.image_key = i.key)
         RETURNING i.key, i.thumb_key",
        keys,
    )
    .fetch_all(exec)
    .await
}
