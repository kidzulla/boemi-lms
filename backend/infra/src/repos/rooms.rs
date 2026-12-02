//! `rooms` table: active rooms per teacher and dashboard counts (S2), closing
//! a room, and the teacher's own rooms with target classes (S3).

use sqlx::{PgExecutor, PgTransaction};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ActiveRoom {
    pub id: Uuid,
    pub title: String,
    pub code: String,
    pub submitted: i64,
    /// Active students in the target classes; `None` when the room has no
    /// target class (ADR-06).
    pub expected: Option<i64>,
}

pub async fn active_for_teacher(
    exec: impl PgExecutor<'_>,
    teacher_id: Uuid,
) -> Result<Vec<ActiveRoom>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT r.id, r.title, r.code::text AS "code!",
             (SELECT count(*) FROM attempts a WHERE a.room_id = r.id AND a.submitted_at IS NOT NULL) AS "submitted!",
             (SELECT count(*) FROM users u
               JOIN room_target_classes rtc ON rtc.class_id = u.class_id
               WHERE rtc.room_id = r.id AND u.role = 'student' AND u.status = 'active') AS "expected!",
             EXISTS (SELECT 1 FROM room_target_classes rtc WHERE rtc.room_id = r.id) AS "has_targets!"
           FROM rooms r
           WHERE r.teacher_id = $1 AND r.status = 'active'
           ORDER BY r.activated_at, r.title"#,
        teacher_id
    )
    .fetch_all(exec)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| ActiveRoom {
            id: r.id,
            title: r.title,
            code: r.code,
            submitted: r.submitted,
            expected: r.has_targets.then_some(r.expected),
        })
        .collect())
}

pub async fn count_active_for_teachers(
    exec: impl PgExecutor<'_>,
    teacher_ids: &[Uuid],
) -> Result<Vec<(Uuid, i64)>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT teacher_id, count(*) AS "n!" FROM rooms
           WHERE status = 'active' AND teacher_id = ANY($1) GROUP BY teacher_id"#,
        teacher_ids
    )
    .fetch_all(exec)
    .await?;
    Ok(rows.into_iter().map(|r| (r.teacher_id, r.n)).collect())
}

pub async fn count_active(exec: impl PgExecutor<'_>) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(r#"SELECT count(*) AS "n!" FROM rooms WHERE status = 'active'"#)
        .fetch_one(exec)
        .await
}

/// Attempts still running inside active rooms (dashboard caption).
pub async fn count_students_in_progress(exec: impl PgExecutor<'_>) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM attempts a
           JOIN rooms r ON r.id = a.room_id
           WHERE a.submitted_at IS NULL AND r.status = 'active'"#
    )
    .fetch_one(exec)
    .await
}

/// Locks the room row and returns its status (`draft`/`active`/`closed`).
pub async fn lock_status(
    tx: &mut PgTransaction<'_>,
    id: Uuid,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM rooms WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut **tx)
    .await
}

pub async fn close(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    closed_at: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE rooms SET status = 'closed', closed_at = $2, updated_at = $2 WHERE id = $1",
        id,
        closed_at
    )
    .execute(exec)
    .await?;
    Ok(())
}

// ---------- S3: teacher's rooms ----------

/// One room as the teacher sees it, with the counts FR-39 shows. The
/// subquery counts are cheap at one-school scale.
#[derive(Debug, Clone)]
pub struct RoomRow {
    pub id: Uuid,
    pub teacher_id: Uuid,
    pub subject_id: Uuid,
    pub subject_name: String,
    pub code: String,
    pub title: String,
    pub opening_text: Option<String>,
    pub start_label_at: Option<OffsetDateTime>,
    pub end_label_at: Option<OffsetDateTime>,
    pub duration_minutes: i32,
    pub shuffle_questions: bool,
    pub shuffle_options: bool,
    /// Focus-violation limit (ADR-19), 2–10.
    pub max_focus_violations: i32,
    pub status: String,
    pub question_count: i32,
    pub locked_at: Option<OffsetDateTime>,
    pub activated_at: Option<OffsetDateTime>,
    pub closed_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub started: i64,
    pub submitted: i64,
    /// Active students in the target classes; `None` without target classes.
    pub expected: Option<i64>,
    /// Target-class students ∪ students with an attempt (S8, ADR-06).
    pub participants: i64,
    /// Mean score of submitted attempts; `None` while none is submitted.
    /// Teacher only (FR-34): students never see it before `closed`.
    pub average_score: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct NewRoom<'a> {
    pub id: Uuid,
    pub teacher_id: Uuid,
    pub subject_id: Uuid,
    pub code: &'a str,
    pub title: &'a str,
    pub opening_text: Option<&'a str>,
    pub start_label_at: Option<OffsetDateTime>,
    pub end_label_at: Option<OffsetDateTime>,
    pub duration_minutes: i32,
    pub shuffle_questions: bool,
    pub shuffle_options: bool,
    pub max_focus_violations: i32,
}

#[derive(Debug, Clone)]
pub struct RoomSettings<'a> {
    pub subject_id: Uuid,
    pub title: &'a str,
    pub opening_text: Option<&'a str>,
    pub start_label_at: Option<OffsetDateTime>,
    pub end_label_at: Option<OffsetDateTime>,
    pub duration_minutes: i32,
    pub shuffle_questions: bool,
    pub shuffle_options: bool,
    pub max_focus_violations: i32,
}

struct RawRoomRow {
    id: Uuid,
    teacher_id: Uuid,
    subject_id: Uuid,
    subject_name: String,
    code: String,
    title: String,
    opening_text: Option<String>,
    start_label_at: Option<OffsetDateTime>,
    end_label_at: Option<OffsetDateTime>,
    duration_minutes: i32,
    shuffle_questions: bool,
    shuffle_options: bool,
    max_focus_violations: i32,
    status: String,
    question_count: i32,
    locked_at: Option<OffsetDateTime>,
    activated_at: Option<OffsetDateTime>,
    closed_at: Option<OffsetDateTime>,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
    started: i64,
    submitted: i64,
    expected: i64,
    has_targets: bool,
    participants: i64,
    average_score: Option<f64>,
}

impl From<RawRoomRow> for RoomRow {
    fn from(r: RawRoomRow) -> Self {
        RoomRow {
            id: r.id,
            teacher_id: r.teacher_id,
            subject_id: r.subject_id,
            subject_name: r.subject_name,
            code: r.code,
            title: r.title,
            opening_text: r.opening_text,
            start_label_at: r.start_label_at,
            end_label_at: r.end_label_at,
            duration_minutes: r.duration_minutes,
            shuffle_questions: r.shuffle_questions,
            shuffle_options: r.shuffle_options,
            max_focus_violations: r.max_focus_violations,
            status: r.status,
            question_count: r.question_count,
            locked_at: r.locked_at,
            activated_at: r.activated_at,
            closed_at: r.closed_at,
            created_at: r.created_at,
            updated_at: r.updated_at,
            started: r.started,
            submitted: r.submitted,
            expected: r.has_targets.then_some(r.expected),
            participants: r.participants,
            average_score: r.average_score,
        }
    }
}

/// Rooms of one teacher, newest change first; `status`/`subject_id`/`id`
/// narrow the result.
pub async fn select_for_teacher(
    exec: impl PgExecutor<'_>,
    teacher_id: Uuid,
    status: Option<&str>,
    subject_id: Option<Uuid>,
    id: Option<Uuid>,
    limit: i64,
    offset: i64,
) -> Result<Vec<RoomRow>, sqlx::Error> {
    let rows = sqlx::query_as!(
        RawRoomRow,
        r#"SELECT r.id, r.teacher_id, r.subject_id, s.name AS subject_name, r.code::text AS "code!",
             r.title, r.opening_text, r.start_label_at, r.end_label_at, r.duration_minutes,
             r.shuffle_questions, r.shuffle_options,
             r.max_focus_violations::int4 AS "max_focus_violations!", r.status::text AS "status!",
             r.question_count, r.locked_at, r.activated_at, r.closed_at, r.created_at, r.updated_at,
             (SELECT count(*) FROM attempts a WHERE a.room_id = r.id) AS "started!",
             (SELECT count(*) FROM attempts a WHERE a.room_id = r.id AND a.submitted_at IS NOT NULL) AS "submitted!",
             (SELECT count(*) FROM users u
               JOIN room_target_classes rtc ON rtc.class_id = u.class_id
               WHERE rtc.room_id = r.id AND u.role = 'student' AND u.status = 'active') AS "expected!",
             EXISTS (SELECT 1 FROM room_target_classes rtc WHERE rtc.room_id = r.id) AS "has_targets!",
             (SELECT count(*) FROM (
                SELECT a.student_id FROM attempts a WHERE a.room_id = r.id
                UNION
                SELECT u.id FROM room_target_classes rtc JOIN users u ON u.class_id = rtc.class_id
                 WHERE rtc.room_id = r.id AND u.role = 'student' AND u.status = 'active') p) AS "participants!",
             (SELECT avg(a.score)::float8 FROM attempts a
               WHERE a.room_id = r.id AND a.submitted_at IS NOT NULL) AS "average_score?"
           FROM rooms r
           JOIN subjects s ON s.id = r.subject_id
           WHERE r.teacher_id = $1
             AND ($2::text IS NULL OR r.status::text = $2)
             AND ($3::uuid IS NULL OR r.subject_id = $3)
             AND ($4::uuid IS NULL OR r.id = $4)
           ORDER BY r.updated_at DESC, r.created_at DESC
           LIMIT $5 OFFSET $6"#,
        teacher_id,
        status,
        subject_id,
        id,
        limit,
        offset
    )
    .fetch_all(exec)
    .await?;
    Ok(rows.into_iter().map(RoomRow::from).collect())
}

pub async fn count_for_teacher(
    exec: impl PgExecutor<'_>,
    teacher_id: Uuid,
    status: Option<&str>,
    subject_id: Option<Uuid>,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM rooms r
           WHERE r.teacher_id = $1
             AND ($2::text IS NULL OR r.status::text = $2)
             AND ($3::uuid IS NULL OR r.subject_id = $3)"#,
        teacher_id,
        status,
        subject_id
    )
    .fetch_one(exec)
    .await
}

/// Owner of a room, `None` when it does not exist. Lets the service answer
/// `403 FORBIDDEN` for another teacher's room (`docs/TRD.md` 12.1).
pub async fn owner_of(exec: impl PgExecutor<'_>, id: Uuid) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar!("SELECT teacher_id FROM rooms WHERE id = $1", id)
        .fetch_optional(exec)
        .await
}

/// `None` both when the room does not exist and when it belongs to another
/// teacher; callers distinguish the two with [`owner_of`].
pub async fn find_for_teacher(
    exec: impl PgExecutor<'_>,
    teacher_id: Uuid,
    id: Uuid,
) -> Result<Option<RoomRow>, sqlx::Error> {
    let rows = select_for_teacher(exec, teacher_id, None, None, Some(id), 1, 0).await?;
    Ok(rows.into_iter().next())
}

#[derive(Debug, Clone)]
pub struct RoomLock {
    pub id: Uuid,
    pub teacher_id: Uuid,
    pub status: String,
    pub locked_at: Option<OffsetDateTime>,
    pub question_count: i32,
    pub max_focus_violations: i32,
}

/// `SELECT … FOR UPDATE` for question mutations; the service checks
/// `teacher_id` against the caller.
pub async fn lock_room(
    tx: &mut PgTransaction<'_>,
    id: Uuid,
) -> Result<Option<RoomLock>, sqlx::Error> {
    sqlx::query_as!(
        RoomLock,
        r#"SELECT id, teacher_id, status::text AS "status!", locked_at, question_count,
                  max_focus_violations::int4 AS "max_focus_violations!"
           FROM rooms WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(&mut **tx)
    .await
}

/// Draf → Aktif (`docs/TRD.md` 6.1): `locked_at` is set only the first time
/// (FR-07) and `question_count` is refreshed from the questions table.
pub async fn activate(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"UPDATE rooms SET status = 'active', activated_at = $2,
             locked_at = COALESCE(locked_at, $2), updated_at = $2,
             question_count = (SELECT count(*) FROM questions q WHERE q.room_id = rooms.id)
           WHERE id = $1"#,
        id,
        now
    )
    .execute(exec)
    .await?;
    Ok(())
}

/// Aktif → Draf (PRD 8.3). `locked_at` stays: the room has been active once.
pub async fn deactivate(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE rooms SET status = 'draft', activated_at = NULL, updated_at = $2 WHERE id = $1",
        id,
        now
    )
    .execute(exec)
    .await?;
    Ok(())
}

pub async fn insert(exec: impl PgExecutor<'_>, room: &NewRoom<'_>) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"INSERT INTO rooms (id, teacher_id, subject_id, code, title, start_label_at, end_label_at,
                              duration_minutes, shuffle_questions, shuffle_options, opening_text,
                              max_focus_violations)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12::int4)"#,
        room.id,
        room.teacher_id,
        room.subject_id,
        room.code,
        room.title,
        room.start_label_at,
        room.end_label_at,
        room.duration_minutes,
        room.shuffle_questions,
        room.shuffle_options,
        room.opening_text,
        room.max_focus_violations
    )
    .execute(exec)
    .await?;
    Ok(())
}

pub async fn update_settings(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    s: &RoomSettings<'_>,
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"UPDATE rooms SET subject_id = $2, title = $3, start_label_at = $4, end_label_at = $5,
             duration_minutes = $6, shuffle_questions = $7, shuffle_options = $8, updated_at = $9,
             opening_text = $10, max_focus_violations = $11::int4
           WHERE id = $1"#,
        id,
        s.subject_id,
        s.title,
        s.start_label_at,
        s.end_label_at,
        s.duration_minutes,
        s.shuffle_questions,
        s.shuffle_options,
        now,
        s.opening_text,
        s.max_focus_violations
    )
    .execute(exec)
    .await?;
    Ok(())
}

pub async fn set_question_count(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    count: i32,
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE rooms SET question_count = $2, updated_at = $3 WHERE id = $1",
        id,
        count,
        now
    )
    .execute(exec)
    .await?;
    Ok(())
}

pub async fn touch(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!("UPDATE rooms SET updated_at = $2 WHERE id = $1", id, now)
        .execute(exec)
        .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct TargetClassRow {
    pub room_id: Uuid,
    pub class_id: Uuid,
    pub name: String,
    pub academic_year: String,
}

pub async fn target_classes(
    exec: impl PgExecutor<'_>,
    room_ids: &[Uuid],
) -> Result<Vec<TargetClassRow>, sqlx::Error> {
    sqlx::query_as!(
        TargetClassRow,
        r#"SELECT rtc.room_id, rtc.class_id, c.name, c.academic_year
           FROM room_target_classes rtc
           JOIN classes c ON c.id = rtc.class_id
           WHERE rtc.room_id = ANY($1)
           ORDER BY c.academic_year DESC, c.name"#,
        room_ids
    )
    .fetch_all(exec)
    .await
}

pub async fn replace_target_classes(
    tx: &mut PgTransaction<'_>,
    room_id: Uuid,
    class_ids: &[Uuid],
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM room_target_classes WHERE room_id = $1",
        room_id
    )
    .execute(&mut **tx)
    .await?;
    sqlx::query!(
        r#"INSERT INTO room_target_classes (room_id, class_id)
           SELECT $1, unnest($2::uuid[]) ON CONFLICT DO NOTHING"#,
        room_id,
        class_ids
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

// ---------- S5: student entry ----------

/// A room as the student entry point sees it (`docs/TRD.md` 6.2). The
/// service treats any status but `active` as `ROOM_UNAVAILABLE`.
#[derive(Debug, Clone)]
pub struct StudentRoomRow {
    pub id: Uuid,
    pub code: String,
    pub title: String,
    pub subject_id: Uuid,
    pub subject_name: String,
    pub teacher_name: String,
    pub opening_text: Option<String>,
    pub duration_minutes: i32,
    pub question_count: i32,
    pub shuffle_questions: bool,
    pub shuffle_options: bool,
    pub status: String,
    /// Focus-violation limit shown to the student (ADR-19).
    pub max_focus_violations: i32,
}

pub async fn find_by_code(
    exec: impl PgExecutor<'_>,
    code: &str,
) -> Result<Option<StudentRoomRow>, sqlx::Error> {
    sqlx::query_as!(
        StudentRoomRow,
        r#"SELECT r.id, r.code, r.title, r.subject_id, s.name AS subject_name,
                  u.full_name AS teacher_name, r.opening_text, r.duration_minutes, r.question_count,
                  r.shuffle_questions, r.shuffle_options, r.status::text AS "status!",
                  r.max_focus_violations::int4 AS "max_focus_violations!"
           FROM rooms r
           JOIN subjects s ON s.id = r.subject_id
           JOIN users u ON u.id = r.teacher_id
           WHERE r.code = $1"#,
        code
    )
    .fetch_optional(exec)
    .await
}

/// `FOR SHARE` on the room row while an attempt is created: students do not
/// block each other, but a concurrent close (`FOR UPDATE`) waits, so no
/// attempt starts in a room that is being closed.
pub async fn share_lock_by_code(
    tx: &mut PgTransaction<'_>,
    code: &str,
) -> Result<Option<StudentRoomRow>, sqlx::Error> {
    sqlx::query_as!(
        StudentRoomRow,
        r#"SELECT r.id, r.code, r.title, r.subject_id, s.name AS subject_name,
                  u.full_name AS teacher_name, r.opening_text, r.duration_minutes, r.question_count,
                  r.shuffle_questions, r.shuffle_options, r.status::text AS "status!",
                  r.max_focus_violations::int4 AS "max_focus_violations!"
           FROM rooms r
           JOIN subjects s ON s.id = r.subject_id
           JOIN users u ON u.id = r.teacher_id
           WHERE r.code = $1
           FOR SHARE OF r"#,
        code
    )
    .fetch_optional(&mut **tx)
    .await
}

/// Current status by id without a lock (attempt-level endpoints).
pub async fn status_of(exec: impl PgExecutor<'_>, id: Uuid) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT status::text AS "status!" FROM rooms WHERE id = $1"#,
        id
    )
    .fetch_optional(exec)
    .await
}

// ---------- S15: focus-violation limit & amnesty (ADR-19) ----------

/// Raises (or sets) the focus-violation limit; the service has already
/// checked ownership, status and the raise-only rule under the row lock.
pub async fn set_focus_limit(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    limit: i32,
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE rooms SET max_focus_violations = $2::int4, updated_at = $3 WHERE id = $1",
        id,
        limit,
        now
    )
    .execute(exec)
    .await?;
    Ok(())
}

/// The room's current limit, read in the transaction that counts a violation
/// (`docs/TRD.md` 6.13): a raise applies to students already working.
pub async fn focus_limit_of(
    exec: impl PgExecutor<'_>,
    id: Uuid,
) -> Result<Option<i32>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT max_focus_violations::int4 AS "limit!" FROM rooms WHERE id = $1"#,
        id
    )
    .fetch_optional(exec)
    .await
}

/// What an amnesty needs from the room, under `FOR SHARE`: a concurrent
/// close (`FOR UPDATE`) waits, so an attempt is never reopened in a room
/// that is being closed (lock order room → attempt, like `close_room`).
#[derive(Debug, Clone)]
pub struct RoomShare {
    pub teacher_id: Uuid,
    pub status: String,
    pub code: String,
    pub max_focus_violations: i32,
}

pub async fn share_lock(
    tx: &mut PgTransaction<'_>,
    id: Uuid,
) -> Result<Option<RoomShare>, sqlx::Error> {
    sqlx::query_as!(
        RoomShare,
        r#"SELECT teacher_id, status::text AS "status!", code::text AS "code!",
                  max_focus_violations::int4 AS "max_focus_violations!"
           FROM rooms WHERE id = $1 FOR SHARE"#,
        id
    )
    .fetch_optional(&mut **tx)
    .await
}
