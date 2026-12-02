//! `attempts` table, the parts `finalize_attempt` needs (`docs/TRD.md` 6.5):
//! row lock, correct-answer count, and the final UPDATE.

use sqlx::{PgExecutor, PgTransaction};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct AttemptLock {
    pub id: Uuid,
    pub submitted_at: Option<OffsetDateTime>,
    pub total_questions: i32,
}

/// Ids of the oldest `limit` attempts in a room that have not been submitted
/// yet (`docs/TRD.md` 6.7: a big room is finalized in batches).
pub async fn open_ids_for_room(
    exec: impl PgExecutor<'_>,
    room_id: Uuid,
    limit: i64,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT id FROM attempts WHERE room_id = $1 AND submitted_at IS NULL
           ORDER BY started_at LIMIT $2"#,
        room_id,
        limit
    )
    .fetch_all(exec)
    .await
}

/// Attempts of a room still running (what a close still has to finalize).
pub async fn count_open_for_room(
    exec: impl PgExecutor<'_>,
    room_id: Uuid,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM attempts WHERE room_id = $1 AND submitted_at IS NULL"#,
        room_id
    )
    .fetch_one(exec)
    .await
}

/// Every attempt of a room, running or submitted (deactivation guard, PRD 8.3).
pub async fn count_for_room(exec: impl PgExecutor<'_>, room_id: Uuid) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM attempts WHERE room_id = $1"#,
        room_id
    )
    .fetch_one(exec)
    .await
}

/// `SELECT … FOR UPDATE` so concurrent submit paths serialise on the row.
pub async fn lock(
    tx: &mut PgTransaction<'_>,
    id: Uuid,
) -> Result<Option<AttemptLock>, sqlx::Error> {
    sqlx::query_as!(
        AttemptLock,
        "SELECT id, submitted_at, total_questions FROM attempts WHERE id = $1 FOR UPDATE",
        id
    )
    .fetch_optional(&mut **tx)
    .await
}

/// Saved answers whose option is the key (`is_correct` never leaves the server).
pub async fn count_correct(
    exec: impl PgExecutor<'_>,
    attempt_id: Uuid,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM attempt_answers aa
           JOIN question_options o ON o.id = aa.option_id
           WHERE aa.attempt_id = $1 AND o.is_correct"#,
        attempt_id
    )
    .fetch_one(exec)
    .await
}

pub async fn finalize(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    submitted_at: OffsetDateTime,
    reason: &str,
    correct_count: i32,
    score: i32,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"UPDATE attempts
           SET submitted_at = $2, submit_reason = ($3::text)::submit_reason,
               correct_count = $4, score = $5
           WHERE id = $1"#,
        id,
        submitted_at,
        reason,
        correct_count,
        score
    )
    .execute(exec)
    .await?;
    Ok(())
}

// ---------- S5: student exam ----------

/// One attempt with everything the student endpoints need. `option_order` is
/// the stored JSON object `{ question_id: [option_id, …] }`.
#[derive(Debug, Clone)]
pub struct AttemptRow {
    pub id: Uuid,
    pub room_id: Uuid,
    pub student_id: Uuid,
    pub started_at: OffsetDateTime,
    pub deadline_at: OffsetDateTime,
    pub submitted_at: Option<OffsetDateTime>,
    pub submit_reason: Option<String>,
    pub total_questions: i32,
    pub question_order: Vec<Uuid>,
    pub option_order: serde_json::Value,
    pub active_session_id: Uuid,
    /// Every counted focus violation of this attempt (`docs/TRD.md` 6.4);
    /// never goes down.
    pub violation_count: i32,
    /// How many of them an amnesty forgave (ADR-19): the count that is
    /// compared with the room's limit is `violation_count - violations_forgiven`.
    pub violations_forgiven: i32,
    pub amnesty_count: i32,
}

#[derive(Debug, Clone)]
pub struct NewAttempt<'a> {
    pub id: Uuid,
    pub room_id: Uuid,
    pub student_id: Uuid,
    pub class_id_snapshot: Uuid,
    pub started_at: OffsetDateTime,
    pub deadline_at: OffsetDateTime,
    pub total_questions: i32,
    pub question_order: &'a [Uuid],
    pub option_order: serde_json::Value,
    pub active_session_id: Uuid,
}

pub async fn find_by_room_student(
    exec: impl PgExecutor<'_>,
    room_id: Uuid,
    student_id: Uuid,
) -> Result<Option<AttemptRow>, sqlx::Error> {
    sqlx::query_as!(
        AttemptRow,
        r#"SELECT id, room_id, student_id, started_at, deadline_at, submitted_at,
                  submit_reason::text AS "submit_reason?", total_questions,
                  question_order, option_order, active_session_id, violation_count,
                  violations_forgiven, amnesty_count
           FROM attempts WHERE room_id = $1 AND student_id = $2"#,
        room_id,
        student_id
    )
    .fetch_optional(exec)
    .await
}

/// `SELECT … FOR UPDATE` with every column, so a student request and the
/// submit paths serialise on the row before deciding what to do.
pub async fn lock_full(
    tx: &mut PgTransaction<'_>,
    id: Uuid,
) -> Result<Option<AttemptRow>, sqlx::Error> {
    sqlx::query_as!(
        AttemptRow,
        r#"SELECT id, room_id, student_id, started_at, deadline_at, submitted_at,
                  submit_reason::text AS "submit_reason?", total_questions,
                  question_order, option_order, active_session_id, violation_count,
                  violations_forgiven, amnesty_count
           FROM attempts WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut **tx)
    .await
}

/// `INSERT … ON CONFLICT (room_id, student_id) DO NOTHING` (`docs/TRD.md`
/// 6.2): `true` when this call created the row, `false` when another request
/// of the same student won the race.
pub async fn insert_if_absent(
    exec: impl PgExecutor<'_>,
    a: &NewAttempt<'_>,
) -> Result<bool, sqlx::Error> {
    let done = sqlx::query!(
        r#"INSERT INTO attempts (id, room_id, student_id, class_id_snapshot, started_at,
             deadline_at, total_questions, question_order, option_order, active_session_id)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
           ON CONFLICT (room_id, student_id) DO NOTHING"#,
        a.id,
        a.room_id,
        a.student_id,
        a.class_id_snapshot,
        a.started_at,
        a.deadline_at,
        a.total_questions,
        a.question_order,
        a.option_order,
        a.active_session_id
    )
    .execute(exec)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// New `session_id` on every start/resume (`docs/TRD.md` 6.2 step 5).
pub async fn set_active_session(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    session_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE attempts SET active_session_id = $2 WHERE id = $1",
        id,
        session_id
    )
    .execute(exec)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct AnswerRow {
    pub question_id: Uuid,
    pub option_id: Uuid,
    pub client_seq: i64,
}

pub async fn answers(
    exec: impl PgExecutor<'_>,
    attempt_id: Uuid,
) -> Result<Vec<AnswerRow>, sqlx::Error> {
    sqlx::query_as!(
        AnswerRow,
        "SELECT question_id, option_id, client_seq FROM attempt_answers WHERE attempt_id = $1",
        attempt_id
    )
    .fetch_all(exec)
    .await
}

pub async fn count_answers(
    exec: impl PgExecutor<'_>,
    attempt_id: Uuid,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM attempt_answers WHERE attempt_id = $1"#,
        attempt_id
    )
    .fetch_one(exec)
    .await
}

/// Idempotent autosave (`docs/TRD.md` 6.3): the row is written only when
/// `client_seq` is newer than what is stored. Returns whether it was applied.
pub async fn upsert_answer(
    exec: impl PgExecutor<'_>,
    attempt_id: Uuid,
    question_id: Uuid,
    option_id: Uuid,
    client_seq: i64,
    saved_at: OffsetDateTime,
) -> Result<bool, sqlx::Error> {
    let done = sqlx::query!(
        r#"INSERT INTO attempt_answers (attempt_id, question_id, option_id, client_seq, saved_at)
           VALUES ($1, $2, $3, $4, $5)
           ON CONFLICT (attempt_id, question_id) DO UPDATE
             SET option_id = EXCLUDED.option_id, client_seq = EXCLUDED.client_seq,
                 saved_at = EXCLUDED.saved_at
             WHERE attempt_answers.client_seq < EXCLUDED.client_seq"#,
        attempt_id,
        question_id,
        option_id,
        client_seq,
        saved_at
    )
    .execute(exec)
    .await?;
    Ok(done.rows_affected() == 1)
}

// ---------- S6: exam resilience ----------

/// One row of `focus_violations` (`docs/TRD.md` 6.4); `occurred_at` is the
/// server clock, the client's timestamp only goes to the audit payload.
/// `page_closed` rows are recorded for the teacher's recap only and never
/// counted (PM decision S6).
pub async fn insert_violation(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    attempt_id: Uuid,
    kind: &str,
    occurred_at: OffsetDateTime,
    duration_ms: Option<i32>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"INSERT INTO focus_violations (id, attempt_id, kind, occurred_at, duration_ms)
           VALUES ($1, $2, ($3::text)::violation_kind, $4, $5)"#,
        id,
        attempt_id,
        kind,
        occurred_at,
        duration_ms
    )
    .execute(exec)
    .await?;
    Ok(())
}

/// Atomic `violation_count + 1` on the (already locked) attempt row; returns
/// the new count.
pub async fn increment_violation_count(
    exec: impl PgExecutor<'_>,
    id: Uuid,
) -> Result<i32, sqlx::Error> {
    sqlx::query_scalar!(
        "UPDATE attempts SET violation_count = violation_count + 1 WHERE id = $1 RETURNING violation_count",
        id
    )
    .fetch_one(exec)
    .await
}

pub async fn count_violations(
    exec: impl PgExecutor<'_>,
    attempt_id: Uuid,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM focus_violations WHERE attempt_id = $1"#,
        attempt_id
    )
    .fetch_one(exec)
    .await
}

/// An open attempt past its deadline, as seen by the sweeper.
#[derive(Debug, Clone, Copy)]
pub struct DueAttempt {
    pub id: Uuid,
    pub room_id: Uuid,
    pub student_id: Uuid,
    pub deadline_at: OffsetDateTime,
}

/// Attempts whose deadline passed before `before` and that are still open,
/// locked for this transaction with `SKIP LOCKED` so several sweepers (or a
/// student request holding the row) never collide (`docs/TRD.md` 6.6). Uses
/// the partial index `attempts_due`.
pub async fn due_attempts(
    tx: &mut PgTransaction<'_>,
    before: OffsetDateTime,
    limit: i64,
) -> Result<Vec<DueAttempt>, sqlx::Error> {
    sqlx::query_as!(
        DueAttempt,
        r#"SELECT id, room_id, student_id, deadline_at FROM attempts
           WHERE submitted_at IS NULL AND deadline_at < $1
           ORDER BY deadline_at
           LIMIT $2
           FOR UPDATE SKIP LOCKED"#,
        before,
        limit
    )
    .fetch_all(&mut **tx)
    .await
}

// ---------- S15: amnesty (ADR-19, `docs/TRD.md` 6.13) ----------

/// The attempt as an amnesty sees it, locked `FOR UPDATE`. The score columns
/// only go to the audit entry when the attempt is reopened.
#[derive(Debug, Clone)]
pub struct AmnestyLock {
    pub id: Uuid,
    pub room_id: Uuid,
    pub student_id: Uuid,
    pub deadline_at: OffsetDateTime,
    pub submitted_at: Option<OffsetDateTime>,
    pub submit_reason: Option<String>,
    pub score: Option<i32>,
    pub correct_count: Option<i32>,
    pub violation_count: i32,
    pub violations_forgiven: i32,
    pub amnesty_count: i32,
}

pub async fn lock_for_amnesty(
    tx: &mut PgTransaction<'_>,
    id: Uuid,
) -> Result<Option<AmnestyLock>, sqlx::Error> {
    sqlx::query_as!(
        AmnestyLock,
        r#"SELECT id, room_id, student_id, deadline_at, submitted_at,
                  submit_reason::text AS "submit_reason?", score, correct_count,
                  violation_count, violations_forgiven, amnesty_count
           FROM attempts WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut **tx)
    .await
}

/// Forgives every counted violation so far: the active count is 0 again
/// while `violation_count` (the total) and the `focus_violations` rows stay.
/// Returns the new `amnesty_count`.
pub async fn forgive_violations(exec: impl PgExecutor<'_>, id: Uuid) -> Result<i32, sqlx::Error> {
    sqlx::query_scalar!(
        r#"UPDATE attempts
           SET violations_forgiven = violation_count, amnesty_count = amnesty_count + 1
           WHERE id = $1 RETURNING amnesty_count"#,
        id
    )
    .fetch_one(exec)
    .await
}

/// Undoes a `focus_violation` submit: the attempt runs again with its saved
/// answers and its original `deadline_at` (no time is added). The new
/// `session_id` locks out the page that was open before.
pub async fn reopen(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    session_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"UPDATE attempts
           SET submitted_at = NULL, submit_reason = NULL, score = NULL, correct_count = NULL,
               active_session_id = $2
           WHERE id = $1"#,
        id,
        session_id
    )
    .execute(exec)
    .await?;
    Ok(())
}

// ---------- S7: tutup room besar & riwayat ----------

/// Open attempts inside rooms that are already `closed` — the remainder a big
/// close left to the background job (`docs/TRD.md` 6.7), or what a crash
/// mid-close left behind. `FOR UPDATE OF a SKIP LOCKED` so the job, the
/// sweeper and a student request never collide.
pub async fn open_in_closed_rooms(
    tx: &mut PgTransaction<'_>,
    limit: i64,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT a.id FROM attempts a
           JOIN rooms r ON r.id = a.room_id
           WHERE a.submitted_at IS NULL AND r.status = 'closed'
           ORDER BY a.started_at
           LIMIT $1
           FOR UPDATE OF a SKIP LOCKED"#,
        limit
    )
    .fetch_all(&mut **tx)
    .await
}

/// One row of a student's history (FR-31): a room with this student's
/// attempt (if any) and whether the room targets their current class. The
/// score columns stay in-process; `services::history` only serializes them
/// for `closed` rooms (FR-30).
#[derive(Debug, Clone)]
pub struct HistoryRow {
    pub room_id: Uuid,
    pub code: String,
    pub title: String,
    pub subject_id: Uuid,
    pub subject_name: String,
    pub teacher_name: String,
    pub question_count: i32,
    pub duration_minutes: i32,
    pub room_status: String,
    pub closed_at: Option<OffsetDateTime>,
    pub in_target_class: bool,
    pub attempt_id: Option<Uuid>,
    pub started_at: Option<OffsetDateTime>,
    pub submitted_at: Option<OffsetDateTime>,
    pub submit_reason: Option<String>,
    pub correct_count: Option<i32>,
    pub total_questions: Option<i32>,
    pub score: Option<i32>,
}

/// Rooms that belong in this student's history: every room with an attempt
/// of theirs, plus every `closed` room whose target classes include
/// `class_id` (ADR-06: target classes drive this status only, never access).
/// Newest first by `COALESCE(submitted_at, started_at, closed_at)`. With
/// `room_id` set, only that room (detail page).
pub async fn history_rows(
    exec: impl PgExecutor<'_>,
    student_id: Uuid,
    class_id: Option<Uuid>,
    room_id: Option<Uuid>,
) -> Result<Vec<HistoryRow>, sqlx::Error> {
    sqlx::query_as!(
        HistoryRow,
        r#"SELECT r.id AS room_id, r.code, r.title, r.subject_id, s.name AS subject_name,
                  u.full_name AS teacher_name, r.question_count, r.duration_minutes,
                  r.status::text AS "room_status!", r.closed_at,
                  EXISTS (SELECT 1 FROM room_target_classes rtc
                          WHERE rtc.room_id = r.id AND rtc.class_id = $2) AS "in_target_class!",
                  a.id AS "attempt_id?", a.started_at AS "started_at?",
                  a.submitted_at AS "submitted_at?", a.submit_reason::text AS "submit_reason?",
                  a.correct_count AS "correct_count?", a.total_questions AS "total_questions?",
                  a.score AS "score?"
           FROM rooms r
           JOIN subjects s ON s.id = r.subject_id
           JOIN users u ON u.id = r.teacher_id
           LEFT JOIN attempts a ON a.room_id = r.id AND a.student_id = $1
           WHERE ($3::uuid IS NULL OR r.id = $3)
             AND (a.id IS NOT NULL
                  OR (r.status = 'closed' AND EXISTS (
                        SELECT 1 FROM room_target_classes rtc
                        WHERE rtc.room_id = r.id AND rtc.class_id = $2)))
           ORDER BY COALESCE(a.submitted_at, a.started_at, r.closed_at) DESC NULLS LAST,
                    r.created_at DESC"#,
        student_id,
        class_id,
        room_id
    )
    .fetch_all(exec)
    .await
}
