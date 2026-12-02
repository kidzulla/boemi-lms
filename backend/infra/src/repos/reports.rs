//! Participants of a room for the teacher's progress, results and `.xlsx`
//! (S8; FR-32–FR-35, FR-40).
//!
//! Participants = active students whose **current** class is a target class
//! of the room (they may not have started) ∪ every student with an attempt
//! (ADR-06: access is not limited by class, so outsiders appear with their
//! own class). The class shown is `attempts.class_id_snapshot` when there is
//! an attempt (a student who moved keeps the class they took the exam in,
//! `docs/TRD.md` 6.10), otherwise the current class.

use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ParticipantRow {
    pub student_id: Uuid,
    pub full_name: String,
    pub nisn: Option<String>,
    pub class_id: Option<Uuid>,
    pub class_name: Option<String>,
    pub academic_year: Option<String>,
    pub in_target_class: bool,
    pub started_at: Option<OffsetDateTime>,
    pub deadline_at: Option<OffsetDateTime>,
    pub submitted_at: Option<OffsetDateTime>,
    pub submit_reason: Option<String>,
    pub correct_count: Option<i32>,
    pub total_questions: Option<i32>,
    pub score: Option<i32>,
    /// `None` until the student starts (S15: the amnesty endpoint needs it).
    pub attempt_id: Option<Uuid>,
    /// Every counted violation; never reset (ADR-19).
    pub violation_count: i32,
    /// Counted violations an amnesty forgave.
    pub violations_forgiven: i32,
    pub amnesty_count: i32,
    /// `page_closed` beacons: a note for the teacher, never a violation
    /// (PM decision S6).
    pub page_closed_count: i64,
}

macro_rules! participants_query {
    ($room_id:expr) => {
        sqlx::query_as!(
            ParticipantRow,
            r#"WITH p AS (
                 SELECT a.student_id FROM attempts a WHERE a.room_id = $1
                 UNION
                 SELECT u.id FROM room_target_classes rtc
                   JOIN users u ON u.class_id = rtc.class_id
                  WHERE rtc.room_id = $1 AND u.role = 'student' AND u.status = 'active'
               )
               SELECT u.id AS "student_id!", u.full_name AS "full_name!", u.nisn,
                      c.id AS "class_id?", c.name AS "class_name?", c.academic_year AS "academic_year?",
                      EXISTS (SELECT 1 FROM room_target_classes rtc
                              WHERE rtc.room_id = $1 AND rtc.class_id = c.id) AS "in_target_class!",
                      a.started_at AS "started_at?", a.deadline_at AS "deadline_at?",
                      a.submitted_at AS "submitted_at?", a.submit_reason::text AS "submit_reason?",
                      a.correct_count AS "correct_count?", a.total_questions AS "total_questions?",
                      a.score AS "score?",
                      a.id AS "attempt_id?",
                      COALESCE(a.violation_count, 0) AS "violation_count!",
                      COALESCE(a.violations_forgiven, 0) AS "violations_forgiven!",
                      COALESCE(a.amnesty_count, 0) AS "amnesty_count!",
                      (SELECT count(*) FROM focus_violations f
                        WHERE f.attempt_id = a.id AND f.kind = 'page_closed') AS "page_closed_count!"
                 FROM p
                 JOIN users u ON u.id = p.student_id
                 LEFT JOIN attempts a ON a.room_id = $1 AND a.student_id = u.id
                 LEFT JOIN classes c ON c.id = COALESCE(a.class_id_snapshot, u.class_id)
                ORDER BY c.name NULLS LAST, u.full_name, u.id"#,
            $room_id
        )
    };
}

/// Every participant of a room, ordered by class then name.
pub async fn participants(
    exec: impl PgExecutor<'_>,
    room_id: Uuid,
) -> Result<Vec<ParticipantRow>, sqlx::Error> {
    participants_query!(room_id).fetch_all(exec).await
}
