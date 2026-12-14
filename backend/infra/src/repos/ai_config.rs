//! `ai_config`: the single provider configuration of the installation
//! (ADR-20, `docs/TRD.md` 4). No row = not configured. The API key only
//! exists here as ciphertext.

use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct AiConfigRow {
    pub provider: String,
    pub base_url: Option<String>,
    pub model: String,
    pub api_key_ciphertext: Vec<u8>,
    pub api_key_hint: String,
    pub key_version: i16,
    pub daily_limit: i16,
    pub max_questions_per_request: i16,
    pub monthly_token_limit: Option<i64>,
    pub enabled: bool,
    /// K10: the super admin allows diagrams on AI drafts (S20).
    pub figures_enabled: bool,
    pub consented_at: OffsetDateTime,
    pub consented_by: Uuid,
    /// Name of the super admin who consented, for the consent line (FR-82).
    pub consented_by_name: Option<String>,
    pub verified_fingerprint: Vec<u8>,
    pub verified_at: OffsetDateTime,
    pub last_error_code: Option<String>,
    pub last_error_at: Option<OffsetDateTime>,
    /// Request shape the model last accepted (`provider::OutputMode` label);
    /// `None` = not known yet.
    pub verified_mode: Option<String>,
    pub updated_at: OffsetDateTime,
}

pub async fn find(exec: impl PgExecutor<'_>) -> Result<Option<AiConfigRow>, sqlx::Error> {
    sqlx::query_as!(
        AiConfigRow,
        r#"SELECT c.provider, c.base_url, c.model, c.api_key_ciphertext, c.api_key_hint,
                  c.key_version,
                  c.daily_limit, c.max_questions_per_request, c.monthly_token_limit,
                  c.enabled, c.figures_enabled, c.consented_at,
                  c.consented_by, u.full_name AS "consented_by_name?",
                  c.verified_fingerprint, c.verified_at, c.last_error_code,
                  c.last_error_at, c.verified_mode, c.updated_at
           FROM ai_config c
           LEFT JOIN users u ON u.id = c.consented_by
           WHERE c.id = 1"#
    )
    .fetch_optional(exec)
    .await
}

/// Arbitrary constant naming the `ai_config` advisory lock.
const CONFIG_LOCK_KEY: i64 = 0x5155_495A_4149_0001;

/// Serialises save, enable, disable, and delete until the transaction ends.
/// An advisory lock, because a row lock cannot protect the first save: with
/// no row yet there is nothing for `FOR UPDATE` to lock.
pub async fn lock(exec: impl PgExecutor<'_>) -> Result<(), sqlx::Error> {
    sqlx::query!("SELECT pg_advisory_xact_lock($1)", CONFIG_LOCK_KEY)
        .execute(exec)
        .await?;
    Ok(())
}

/// Every stored value of the configuration, already decided by the service.
#[derive(Debug, Clone)]
pub struct AiConfigUpsert<'a> {
    pub provider: &'a str,
    pub base_url: Option<&'a str>,
    pub model: &'a str,
    pub api_key_ciphertext: &'a [u8],
    pub api_key_hint: &'a str,
    pub key_version: i16,
    pub daily_limit: i16,
    pub max_questions_per_request: i16,
    pub monthly_token_limit: Option<i64>,
    pub enabled: bool,
    pub consented_at: OffsetDateTime,
    pub consented_by: Uuid,
    pub verified_fingerprint: &'a [u8],
    pub verified_at: OffsetDateTime,
    pub last_error_code: Option<&'a str>,
    pub last_error_at: Option<OffsetDateTime>,
    pub verified_mode: Option<&'a str>,
}

pub async fn upsert(
    exec: impl PgExecutor<'_>,
    row: &AiConfigUpsert<'_>,
    updated_by: Uuid,
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"INSERT INTO ai_config (
               id, provider, base_url, model, api_key_ciphertext, api_key_hint, key_version,
               daily_limit, max_questions_per_request, monthly_token_limit,
               enabled, consented_at, consented_by, verified_fingerprint, verified_at,
               last_error_code, last_error_at, verified_mode, updated_at, updated_by)
           VALUES (1, $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15,
                   $16, $17, $18, $19)
           ON CONFLICT (id) DO UPDATE SET
               provider = EXCLUDED.provider,
               base_url = EXCLUDED.base_url,
               model = EXCLUDED.model,
               api_key_ciphertext = EXCLUDED.api_key_ciphertext,
               api_key_hint = EXCLUDED.api_key_hint,
               key_version = EXCLUDED.key_version,
               daily_limit = EXCLUDED.daily_limit,
               max_questions_per_request = EXCLUDED.max_questions_per_request,
               monthly_token_limit = EXCLUDED.monthly_token_limit,
               enabled = EXCLUDED.enabled,
               consented_at = EXCLUDED.consented_at,
               consented_by = EXCLUDED.consented_by,
               verified_fingerprint = EXCLUDED.verified_fingerprint,
               verified_at = EXCLUDED.verified_at,
               last_error_code = EXCLUDED.last_error_code,
               last_error_at = EXCLUDED.last_error_at,
               verified_mode = EXCLUDED.verified_mode,
               updated_at = EXCLUDED.updated_at,
               updated_by = EXCLUDED.updated_by"#,
        row.provider,
        row.base_url,
        row.model,
        row.api_key_ciphertext,
        row.api_key_hint,
        row.key_version,
        row.daily_limit,
        row.max_questions_per_request,
        row.monthly_token_limit,
        row.enabled,
        row.consented_at,
        row.consented_by,
        row.verified_fingerprint,
        row.verified_at,
        row.last_error_code,
        row.last_error_at,
        row.verified_mode,
        now,
        updated_by,
    )
    .execute(exec)
    .await?;
    Ok(())
}

/// Returns `false` when there is no configuration to switch.
pub async fn set_enabled(
    exec: impl PgExecutor<'_>,
    enabled: bool,
    updated_by: Uuid,
    now: OffsetDateTime,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query!(
        "UPDATE ai_config SET enabled = $1, updated_at = $2, updated_by = $3 WHERE id = 1",
        enabled,
        now,
        updated_by,
    )
    .execute(exec)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// K10: allows or forbids diagrams on AI drafts. Kept apart from [`upsert`]
/// so a save that does not mention the switch leaves it as it is.
pub async fn set_figures_enabled(
    exec: impl PgExecutor<'_>,
    figures_enabled: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE ai_config SET figures_enabled = $1 WHERE id = 1",
        figures_enabled,
    )
    .execute(exec)
    .await?;
    Ok(())
}

/// A successful test of the stored connection: refreshes `verified_at`, which
/// also ends a "Bermasalah" status caused by an older error (6.14).
///
/// Conditional on the fingerprint that was tested, so a save that lands in
/// between is never stamped with a test of the previous connection.
///
/// `verified_mode` is the request shape the probe proved; `None` (the test
/// only listed models) keeps the stored one.
pub async fn mark_verified(
    exec: impl PgExecutor<'_>,
    tested_fingerprint: &[u8],
    verified_mode: Option<&str>,
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE ai_config
         SET verified_at = $1, last_error_code = NULL, last_error_at = NULL,
             verified_mode = COALESCE($3, verified_mode)
         WHERE id = 1 AND verified_fingerprint = $2",
        now,
        tested_fingerprint,
        verified_mode,
    )
    .execute(exec)
    .await?;
    Ok(())
}

/// A generate request hit a configuration problem (key refused, balance
/// empty, model gone): the feature becomes "Bermasalah" until the next
/// successful connection test (6.14). Conditional on the fingerprint the
/// request ran with, so a configuration saved meanwhile is not blamed.
pub async fn mark_error(
    exec: impl PgExecutor<'_>,
    fingerprint: &[u8],
    error_code: &str,
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE ai_config SET last_error_code = $1, last_error_at = $2
         WHERE id = 1 AND verified_fingerprint = $3",
        error_code,
        now,
        fingerprint,
    )
    .execute(exec)
    .await?;
    Ok(())
}

/// A generate call found the request shape the model accepts now (it
/// differed from the stored one). Conditional on the fingerprint the request
/// ran with, like [`mark_error`].
pub async fn set_verified_mode(
    exec: impl PgExecutor<'_>,
    fingerprint: &[u8],
    verified_mode: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE ai_config SET verified_mode = $1 WHERE id = 1 AND verified_fingerprint = $2",
        verified_mode,
        fingerprint,
    )
    .execute(exec)
    .await?;
    Ok(())
}

/// Removes the configuration; `ai_generations` history stays (FR-87).
pub async fn delete(exec: impl PgExecutor<'_>) -> Result<bool, sqlx::Error> {
    let result = sqlx::query!("DELETE FROM ai_config WHERE id = 1")
        .execute(exec)
        .await?;
    Ok(result.rows_affected() > 0)
}
