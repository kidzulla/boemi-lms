//! Read side of `ai_generations` (`docs/TRD.md` 4): the usage page of the
//! super admin (FR-84) and the teacher's daily quota. Rows are written by the
//! generate pipeline in S18.

use sqlx::PgExecutor;
use time::Date;
use uuid::Uuid;

/// One teacher's totals in a period. Costs stay split by currency (K6).
#[derive(Debug, Clone)]
pub struct TeacherUsageRow {
    pub teacher_id: Uuid,
    pub full_name: String,
    pub succeeded: i64,
    pub failed: i64,
    pub blocked: i64,
    pub questions: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cost_usd: Option<f64>,
    pub cost_idr: Option<f64>,
}

/// Usage per teacher for local days `from..=to`. Only teachers with at least
/// one request in the period appear.
pub async fn by_teacher(
    exec: impl PgExecutor<'_>,
    from: Date,
    to: Date,
) -> Result<Vec<TeacherUsageRow>, sqlx::Error> {
    sqlx::query_as!(
        TeacherUsageRow,
        r#"SELECT g.teacher_id, u.full_name,
                  COUNT(*) FILTER (WHERE g.status = 'succeeded') AS "succeeded!",
                  COUNT(*) FILTER (WHERE g.status = 'failed') AS "failed!",
                  COUNT(*) FILTER (WHERE g.status = 'blocked') AS "blocked!",
                  COALESCE(SUM(g.produced_count), 0)::bigint AS "questions!",
                  COALESCE(SUM(g.input_tokens), 0)::bigint AS "input_tokens!",
                  COALESCE(SUM(g.output_tokens), 0)::bigint AS "output_tokens!",
                  SUM(g.cost_estimate) FILTER (WHERE g.cost_currency = 'USD') AS cost_usd,
                  SUM(g.cost_estimate) FILTER (WHERE g.cost_currency = 'IDR') AS cost_idr
           FROM ai_generations g
           JOIN users u ON u.id = g.teacher_id
           WHERE g.quota_day BETWEEN $1 AND $2
           GROUP BY g.teacher_id, u.full_name"#,
        from,
        to,
    )
    .fetch_all(exec)
    .await
}

/// Input + output tokens of every request in local days `from..=to` (K9).
pub async fn tokens_between(
    exec: impl PgExecutor<'_>,
    from: Date,
    to: Date,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT COALESCE(SUM(input_tokens + output_tokens), 0)::bigint AS "tokens!"
           FROM ai_generations
           WHERE quota_day BETWEEN $1 AND $2"#,
        from,
        to,
    )
    .fetch_one(exec)
    .await
}

/// Requests of this teacher that count toward today's quota (FR-92).
pub async fn quota_used(
    exec: impl PgExecutor<'_>,
    teacher_id: Uuid,
    day: Date,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT COUNT(*) AS "used!"
           FROM ai_generations
           WHERE teacher_id = $1 AND quota_day = $2 AND counts_toward_quota"#,
        teacher_id,
        day,
    )
    .fetch_one(exec)
    .await
}

/// The teacher's request that is still running, if any (FR-93).
pub async fn active_generation(
    exec: impl PgExecutor<'_>,
    teacher_id: Uuid,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT id FROM ai_generations
           WHERE teacher_id = $1
             AND status IN ('relevance_check', 'awaiting_confirmation', 'generating')"#,
        teacher_id,
    )
    .fetch_optional(exec)
    .await
}
