//! Write side of `ai_generations` (S18, ADR-22, `docs/TRD.md` 4 and 6.14):
//! one row per generate request, moved through its statuses by the
//! background task and the teacher's confirm / cancel / save.
//!
//! Every transition is a single `UPDATE … WHERE status = …`, so when the
//! task, a cancel, and an expiry race, exactly one of them wins and the
//! others see `false`.

use serde_json::Value;
use sqlx::{PgExecutor, PgTransaction};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

/// Name of the partial unique index "one running request per teacher".
const ONE_RUNNING_INDEX: &str = "ai_generations_one_running";

#[derive(Debug, Clone)]
pub struct GenerationRow {
    pub id: Uuid,
    pub teacher_id: Uuid,
    pub room_id: Uuid,
    pub params: Value,
    pub provider: String,
    pub model: String,
    pub prompt_version: String,
    pub status: String,
    pub relevance: Option<Value>,
    pub error_code: Option<String>,
    /// Carries `is_correct`: only ever returned to the owning teacher.
    pub drafts: Option<Value>,
    pub requested_count: i32,
    pub produced_count: i32,
    pub discarded_count: i32,
    pub saved_count: i32,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub created_at: OffsetDateTime,
    pub finished_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone)]
pub struct NewGeneration<'a> {
    pub id: Uuid,
    pub teacher_id: Uuid,
    pub room_id: Uuid,
    pub params: &'a Value,
    pub provider: &'a str,
    pub model: &'a str,
    pub prompt_version: &'a str,
    pub requested_count: i32,
    /// Local day per `REPORT_UTC_OFFSET` (K4).
    pub quota_day: Date,
    pub now: OffsetDateTime,
}

/// Tokens one run adds to a request, and the price to estimate its cost
/// with (K6). Tokens are added in SQL (`input_tokens = input_tokens + …`),
/// never written as totals computed from an earlier read, so a cancel and a
/// finishing task cannot overwrite each other's tokens (FR-92).
#[derive(Debug, Clone, Copy, Default)]
pub struct UsageDelta<'a> {
    pub input_tokens: i64,
    pub output_tokens: i64,
    /// Price per one million tokens; `None`: no price is known for the model,
    /// and the cost estimate stays empty.
    pub price_input_per_mtok: Option<f64>,
    pub price_output_per_mtok: Option<f64>,
    pub cost_currency: Option<&'a str>,
}

/// `true` when an insert hit "one running request per teacher" (FR-93).
pub fn is_running_conflict(err: &sqlx::Error) -> bool {
    err.as_database_error()
        .is_some_and(|db| db.constraint() == Some(ONE_RUNNING_INDEX))
}

/// Registers a request in `relevance_check`.
pub async fn insert(exec: impl PgExecutor<'_>, new: &NewGeneration<'_>) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO ai_generations
           (id, teacher_id, room_id, params, provider, model, prompt_version, status,
            requested_count, quota_day, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, 'relevance_check', $8, $9, $10)",
        new.id,
        new.teacher_id,
        new.room_id,
        new.params,
        new.provider,
        new.model,
        new.prompt_version,
        new.requested_count,
        new.quota_day,
        new.now,
    )
    .execute(exec)
    .await?;
    Ok(())
}

pub async fn find(
    exec: impl PgExecutor<'_>,
    id: Uuid,
) -> Result<Option<GenerationRow>, sqlx::Error> {
    sqlx::query_as!(
        GenerationRow,
        "SELECT id, teacher_id, room_id, params, provider, model, prompt_version, status,
                relevance, error_code, drafts, requested_count, produced_count,
                discarded_count, saved_count, input_tokens, output_tokens, created_at,
                finished_at
         FROM ai_generations WHERE id = $1",
        id
    )
    .fetch_optional(exec)
    .await
}

/// Stores the relevance result and moves `relevance_check` on to
/// `generating` or `awaiting_confirmation`.
pub async fn set_relevance(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    relevance: &Value,
    next_status: &str,
    usage: UsageDelta<'_>,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query!(
        "UPDATE ai_generations
         SET relevance = $2, status = $3,
             cost_estimate = CASE WHEN $6::float8 IS NULL OR $7::float8 IS NULL THEN cost_estimate
               ELSE ((input_tokens + $4) * $6 + (output_tokens + $5) * $7) / 1000000.0 END,
             cost_currency = COALESCE($8, cost_currency),
             input_tokens = input_tokens + $4, output_tokens = output_tokens + $5
         WHERE id = $1 AND status = 'relevance_check'",
        id,
        relevance,
        next_status,
        usage.input_tokens,
        usage.output_tokens,
        usage.price_input_per_mtok,
        usage.price_output_per_mtok,
        usage.cost_currency,
    )
    .execute(exec)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// The teacher chose "Tetap buat soal": `awaiting_confirmation` → `generating`.
pub async fn confirm(exec: impl PgExecutor<'_>, id: Uuid) -> Result<bool, sqlx::Error> {
    let result = sqlx::query!(
        "UPDATE ai_generations SET status = 'generating'
         WHERE id = $1 AND status = 'awaiting_confirmation'",
        id
    )
    .execute(exec)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// `generating` → `succeeded`: the only transition that uses up quota (FR-92).
pub async fn finish_succeeded(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    drafts: &Value,
    produced_count: i32,
    discarded_count: i32,
    usage: UsageDelta<'_>,
    now: OffsetDateTime,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query!(
        "UPDATE ai_generations
         SET status = 'succeeded', counts_toward_quota = true, drafts = $2,
             produced_count = $3, discarded_count = $4, finished_at = $10,
             cost_estimate = CASE WHEN $7::float8 IS NULL OR $8::float8 IS NULL THEN cost_estimate
               ELSE ((input_tokens + $5) * $7 + (output_tokens + $6) * $8) / 1000000.0 END,
             cost_currency = COALESCE($9, cost_currency),
             input_tokens = input_tokens + $5, output_tokens = output_tokens + $6
         WHERE id = $1 AND status = 'generating'",
        id,
        drafts,
        produced_count,
        discarded_count,
        usage.input_tokens,
        usage.output_tokens,
        usage.price_input_per_mtok,
        usage.price_output_per_mtok,
        usage.cost_currency,
        now,
    )
    .execute(exec)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Ends a running request as `blocked`, `failed`, or `cancelled`. Quota is
/// untouched; the tokens already used are recorded.
#[allow(clippy::too_many_arguments)]
pub async fn finish(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    status: &str,
    error_code: Option<&str>,
    relevance: Option<&Value>,
    usage: UsageDelta<'_>,
    now: OffsetDateTime,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query!(
        "UPDATE ai_generations
         SET status = $2, error_code = $3, relevance = COALESCE($4, relevance),
             finished_at = $10,
             cost_estimate = CASE WHEN $7::float8 IS NULL OR $8::float8 IS NULL THEN cost_estimate
               ELSE ((input_tokens + $5) * $7 + (output_tokens + $6) * $8) / 1000000.0 END,
             cost_currency = COALESCE($9, cost_currency),
             input_tokens = input_tokens + $5, output_tokens = output_tokens + $6
         WHERE id = $1
           AND status IN ('relevance_check', 'awaiting_confirmation', 'generating')",
        id,
        status,
        error_code,
        relevance,
        usage.input_tokens,
        usage.output_tokens,
        usage.price_input_per_mtok,
        usage.price_output_per_mtok,
        usage.cost_currency,
        now,
    )
    .execute(exec)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Adds tokens without touching the status: a request that was ended by
/// someone else (cancel, expiry) while the provider was still answering
/// (FR-92: tokens always count in usage).
pub async fn add_usage(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    usage: UsageDelta<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE ai_generations
         SET cost_estimate = CASE WHEN $4::float8 IS NULL OR $5::float8 IS NULL THEN cost_estimate
               ELSE ((input_tokens + $2) * $4 + (output_tokens + $3) * $5) / 1000000.0 END,
             cost_currency = COALESCE($6, cost_currency),
             input_tokens = input_tokens + $2, output_tokens = output_tokens + $3
         WHERE id = $1",
        id,
        usage.input_tokens,
        usage.output_tokens,
        usage.price_input_per_mtok,
        usage.price_output_per_mtok,
        usage.cost_currency,
    )
    .execute(exec)
    .await?;
    Ok(())
}

/// Running rows that no task of this process is working on and that are
/// older than any run may take: a task that panicked, a result that could
/// not be saved, or a failed recovery at startup. They fail as
/// `interrupted`, so they stop holding the teacher's single slot.
pub async fn fail_stale(
    exec: impl PgExecutor<'_>,
    tracked: &[Uuid],
    cutoff: OffsetDateTime,
    now: OffsetDateTime,
) -> Result<Vec<EndedRow>, sqlx::Error> {
    sqlx::query_as!(
        EndedRow,
        "UPDATE ai_generations
         SET status = 'failed', error_code = 'interrupted', finished_at = $3
         WHERE status IN ('relevance_check', 'generating')
           AND created_at < $2
           AND NOT (id = ANY($1))
         RETURNING id, teacher_id, room_id",
        tracked,
        cutoff,
        now,
    )
    .fetch_all(exec)
    .await
}

/// A request ended by the server rather than by its own task.
#[derive(Debug, Clone)]
pub struct EndedRow {
    pub id: Uuid,
    pub teacher_id: Uuid,
    pub room_id: Uuid,
}

/// After a restart no task is left for rows still in `relevance_check` or
/// `generating`: they become `failed` (`interrupted`), quota untouched.
/// Rows waiting for the teacher need no task and are left alone.
pub async fn fail_interrupted(
    exec: impl PgExecutor<'_>,
    now: OffsetDateTime,
) -> Result<Vec<EndedRow>, sqlx::Error> {
    sqlx::query_as!(
        EndedRow,
        "UPDATE ai_generations
         SET status = 'failed', error_code = 'interrupted', finished_at = $1
         WHERE status IN ('relevance_check', 'generating')
         RETURNING id, teacher_id, room_id",
        now
    )
    .fetch_all(exec)
    .await
}

/// Ends "Sebagian relevan" warnings nobody answered since `cutoff`, so they
/// stop holding the teacher's single slot. `teacher_id` narrows it to one
/// teacher.
pub async fn expire_confirmations(
    exec: impl PgExecutor<'_>,
    teacher_id: Option<Uuid>,
    cutoff: OffsetDateTime,
    now: OffsetDateTime,
) -> Result<Vec<EndedRow>, sqlx::Error> {
    sqlx::query_as!(
        EndedRow,
        "UPDATE ai_generations
         SET status = 'cancelled', error_code = 'confirmation_expired', finished_at = $3
         WHERE status = 'awaiting_confirmation'
           AND ($1::uuid IS NULL OR teacher_id = $1)
           AND COALESCE((relevance->>'decided_at')::timestamptz, created_at) < $2
         RETURNING id, teacher_id, room_id",
        teacher_id,
        cutoff,
        now,
    )
    .fetch_all(exec)
    .await
}

/// K8: drafts of requests finished before `cutoff` are emptied. The row
/// itself stays for the usage page.
pub async fn clear_expired_drafts(
    exec: impl PgExecutor<'_>,
    cutoff: OffsetDateTime,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query!(
        "UPDATE ai_generations SET drafts = NULL
         WHERE drafts IS NOT NULL AND finished_at < $1",
        cutoff
    )
    .execute(exec)
    .await?;
    Ok(result.rows_affected())
}

/// What `questions/batch` needs to know about the request it saves from.
#[derive(Debug, Clone)]
pub struct SaveLock {
    pub teacher_id: Uuid,
    pub room_id: Uuid,
    pub status: String,
    pub saved_count: i32,
    pub provider: String,
    pub model: String,
    pub prompt_version: String,
}

/// `SELECT … FOR UPDATE`, so two saves from the same request cannot both pass.
pub async fn lock_for_save(
    tx: &mut PgTransaction<'_>,
    id: Uuid,
) -> Result<Option<SaveLock>, sqlx::Error> {
    sqlx::query_as!(
        SaveLock,
        "SELECT teacher_id, room_id, status, saved_count, provider, model, prompt_version
         FROM ai_generations WHERE id = $1 FOR UPDATE",
        id
    )
    .fetch_optional(&mut **tx)
    .await
}

/// The teacher's newest finished request for this room whose drafts are
/// still waiting to be reviewed (K8): succeeded, not saved, not emptied,
/// and finished after `cutoff`.
pub async fn reviewable(
    exec: impl PgExecutor<'_>,
    teacher_id: Uuid,
    room_id: Uuid,
    cutoff: OffsetDateTime,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT id FROM ai_generations
         WHERE teacher_id = $1 AND room_id = $2 AND status = 'succeeded'
           AND saved_count = 0 AND drafts IS NOT NULL AND finished_at > $3
         ORDER BY finished_at DESC
         LIMIT 1",
        teacher_id,
        room_id,
        cutoff,
    )
    .fetch_optional(exec)
    .await
}

/// The teacher does not want these drafts: empty them now instead of after
/// 24 hours. Only for a succeeded request that was never saved.
pub async fn discard_drafts(exec: impl PgExecutor<'_>, id: Uuid) -> Result<bool, sqlx::Error> {
    let result = sqlx::query!(
        "UPDATE ai_generations SET drafts = NULL
         WHERE id = $1 AND status = 'succeeded' AND saved_count = 0 AND drafts IS NOT NULL",
        id
    )
    .execute(exec)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// The drafts became questions: remember how many and empty the drafts.
pub async fn mark_saved(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    saved_count: i32,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE ai_generations SET saved_count = $2, drafts = NULL WHERE id = $1",
        id,
        saved_count,
    )
    .execute(exec)
    .await?;
    Ok(())
}
