//! Read-only queries for the monitoring dashboard (S11, ADR-15).
//!
//! Participants follow the teacher progress rule of S8
//! ([`super::reports`]): active students whose current class is a target
//! class ∪ every student with an attempt, class from `class_id_snapshot`
//! when there is an attempt. The query is separate on purpose: it never
//! selects `nisn`, `score`, `correct_count`, or answers, so those cannot
//! reach a proctor even by a serialization mistake (FR-57).

use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

/// A room looked up by Room ID for the dashboard.
#[derive(Debug, Clone)]
pub struct MonitorRoomRow {
    pub id: Uuid,
    pub code: String,
    pub title: String,
    pub teacher_id: Uuid,
    pub teacher_name: String,
    pub subject_name: String,
    pub status: String,
    pub closed_at: Option<OffsetDateTime>,
    /// Students who opened an attempt ("{n} siswa sudah masuk").
    pub entered_count: i64,
}

pub async fn rooms_by_codes(
    exec: impl PgExecutor<'_>,
    codes: &[String],
) -> Result<Vec<MonitorRoomRow>, sqlx::Error> {
    sqlx::query_as!(
        MonitorRoomRow,
        r#"SELECT r.id, r.code::text AS "code!", r.title, r.teacher_id,
                  u.full_name AS teacher_name, s.name AS subject_name,
                  r.status::text AS "status!", r.closed_at,
                  (SELECT count(*) FROM attempts a WHERE a.room_id = r.id) AS "entered_count!"
           FROM rooms r
           JOIN subjects s ON s.id = r.subject_id
           JOIN users u ON u.id = r.teacher_id
           WHERE r.code = ANY($1)"#,
        codes
    )
    .fetch_all(exec)
    .await
}

/// One participant of a monitored room. No score, NISN, or answers.
#[derive(Debug, Clone)]
pub struct MonitorParticipantRow {
    pub room_id: Uuid,
    pub student_id: Uuid,
    pub full_name: String,
    pub class_name: Option<String>,
    pub started_at: Option<OffsetDateTime>,
    pub deadline_at: Option<OffsetDateTime>,
    pub submitted_at: Option<OffsetDateTime>,
    pub submit_reason: Option<String>,
    /// Every counted violation; never reset (ADR-19).
    pub violation_count: i32,
    /// Counted violations an amnesty forgave.
    pub violations_forgiven: i32,
    pub amnesty_count: i32,
    /// The room's focus-violation limit.
    pub max_focus_violations: i32,
    /// Latest counted violation (`tab_hidden` / `window_blur`), server time.
    pub last_violation_kind: Option<String>,
    pub last_violation_at: Option<OffsetDateTime>,
    /// `page_closed` beacons: a note, never a violation (PM decision S6).
    pub page_closed_count: i64,
}

pub async fn participants(
    exec: impl PgExecutor<'_>,
    room_ids: &[Uuid],
) -> Result<Vec<MonitorParticipantRow>, sqlx::Error> {
    sqlx::query_as!(
        MonitorParticipantRow,
        r#"WITH p AS (
             SELECT a.room_id, a.student_id FROM attempts a WHERE a.room_id = ANY($1)
             UNION
             SELECT rtc.room_id, u.id FROM room_target_classes rtc
               JOIN users u ON u.class_id = rtc.class_id
              WHERE rtc.room_id = ANY($1) AND u.role = 'student' AND u.status = 'active'
           )
           SELECT p.room_id AS "room_id!", u.id AS "student_id!", u.full_name AS "full_name!",
                  c.name AS "class_name?",
                  a.started_at AS "started_at?", a.deadline_at AS "deadline_at?",
                  a.submitted_at AS "submitted_at?", a.submit_reason::text AS "submit_reason?",
                  COALESCE(a.violation_count, 0) AS "violation_count!",
                  COALESCE(a.violations_forgiven, 0) AS "violations_forgiven!",
                  COALESCE(a.amnesty_count, 0) AS "amnesty_count!",
                  r.max_focus_violations::int4 AS "max_focus_violations!",
                  lv.kind::text AS "last_violation_kind?", lv.occurred_at AS "last_violation_at?",
                  (SELECT count(*) FROM focus_violations f
                    WHERE f.attempt_id = a.id AND f.kind = 'page_closed') AS "page_closed_count!"
             FROM p
             JOIN rooms r ON r.id = p.room_id
             JOIN users u ON u.id = p.student_id
             LEFT JOIN attempts a ON a.room_id = p.room_id AND a.student_id = u.id
             LEFT JOIN classes c ON c.id = COALESCE(a.class_id_snapshot, u.class_id)
             LEFT JOIN LATERAL (
               SELECT f.kind, f.occurred_at FROM focus_violations f
                WHERE f.attempt_id = a.id AND f.kind <> 'page_closed'
                ORDER BY f.occurred_at DESC LIMIT 1
             ) lv ON true
            ORDER BY c.name NULLS LAST, u.full_name, u.id"#,
        room_ids
    )
    .fetch_all(exec)
    .await
}

/// One participant read by the live-stream publisher right after a commit
/// (S13, `docs/TRD.md` 6.11: one query per event, only when the room has a
/// subscriber). Same columns and rules as [`participants`], plus the room
/// fields the event needs. No score, NISN, or answers.
#[derive(Debug, Clone)]
pub struct MonitorLiveRow {
    pub room_code: String,
    pub room_status: String,
    pub participant: MonitorParticipantRow,
}

pub async fn participant_of(
    exec: impl PgExecutor<'_>,
    room_id: Uuid,
    student_id: Uuid,
) -> Result<Option<MonitorLiveRow>, sqlx::Error> {
    let row = sqlx::query!(
        r#"SELECT r.code::text AS "room_code!", r.status::text AS "room_status!",
                  u.id AS "student_id!", u.full_name AS "full_name!",
                  c.name AS "class_name?",
                  a.started_at AS "started_at?", a.deadline_at AS "deadline_at?",
                  a.submitted_at AS "submitted_at?", a.submit_reason::text AS "submit_reason?",
                  COALESCE(a.violation_count, 0) AS "violation_count!",
                  COALESCE(a.violations_forgiven, 0) AS "violations_forgiven!",
                  COALESCE(a.amnesty_count, 0) AS "amnesty_count!",
                  r.max_focus_violations::int4 AS "max_focus_violations!",
                  lv.kind::text AS "last_violation_kind?", lv.occurred_at AS "last_violation_at?",
                  (SELECT count(*) FROM focus_violations f
                    WHERE f.attempt_id = a.id AND f.kind = 'page_closed') AS "page_closed_count!"
             FROM rooms r
             JOIN users u ON u.id = $2
             LEFT JOIN attempts a ON a.room_id = r.id AND a.student_id = u.id
             LEFT JOIN classes c ON c.id = COALESCE(a.class_id_snapshot, u.class_id)
             LEFT JOIN LATERAL (
               SELECT f.kind, f.occurred_at FROM focus_violations f
                WHERE f.attempt_id = a.id AND f.kind <> 'page_closed'
                ORDER BY f.occurred_at DESC LIMIT 1
             ) lv ON true
            WHERE r.id = $1"#,
        room_id,
        student_id
    )
    .fetch_optional(exec)
    .await?;
    Ok(row.map(|r| MonitorLiveRow {
        room_code: r.room_code,
        room_status: r.room_status,
        participant: MonitorParticipantRow {
            room_id,
            student_id: r.student_id,
            full_name: r.full_name,
            class_name: r.class_name,
            started_at: r.started_at,
            deadline_at: r.deadline_at,
            submitted_at: r.submitted_at,
            submit_reason: r.submit_reason,
            violation_count: r.violation_count,
            violations_forgiven: r.violations_forgiven,
            amnesty_count: r.amnesty_count,
            max_focus_violations: r.max_focus_violations,
            last_violation_kind: r.last_violation_kind,
            last_violation_at: r.last_violation_at,
            page_closed_count: r.page_closed_count,
        },
    }))
}
