//! S4: `/teacher/rooms/{id}/{activate,deactivate,close,duplicate}`
//! (FR-05–FR-10, PRD 8.3, `docs/TRD.md` 6.1 & 6.7): readiness, lock,
//! deactivation guard, close through `finalize_attempt`, duplication,
//! ownership and role matrix.

use axum::http::{Method, StatusCode};
use boemi_domain::auth::Role;
use boemi_test_support::{
    TestApp, TestRequest, UserBuilder, assert_role_matrix, teacher_with_assignment,
};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

async fn create_room(app: &TestApp, cookie: &str, subject_id: Uuid, class_id: Uuid) -> Value {
    let res = app
        .send(
            TestRequest::post("/api/v1/teacher/rooms")
                .session(cookie)
                .json(json!({
                    "title": "UH Aktivasi",
                    "subject_id": subject_id,
                    "target_class_ids": [class_id],
                    "duration_minutes": 30,
                    "shuffle_questions": true,
                })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    res.json.unwrap()
}

fn question(body: &str, correct: usize) -> Value {
    json!({
        "body": body,
        "options": [
            { "body": "A", "is_correct": correct == 0 },
            { "body": "B", "is_correct": correct == 1 },
            { "body": "C", "is_correct": correct == 2 },
        ]
    })
}

async fn add_question(app: &TestApp, cookie: &str, room_id: &str, body: Value) -> Value {
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/teacher/rooms/{room_id}/questions"))
                .session(cookie)
                .json(body),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    res.json.unwrap()
}

/// The editor refuses keyless questions; S4 must still catch rows that
/// reached the database another way (older data, direct SQL).
async fn insert_keyless_question(pool: &PgPool, room_id: &str, position: i32) -> Uuid {
    let room_id: Uuid = room_id.parse().unwrap();
    let qid = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO questions (id, room_id, position, body) VALUES ($1, $2, $3, 'Tanpa kunci')",
    )
    .bind(qid)
    .bind(room_id)
    .bind(position)
    .execute(pool)
    .await
    .unwrap();
    for pos in 1..=2 {
        sqlx::query("INSERT INTO question_options (id, question_id, position, body, is_correct) VALUES ($1, $2, $3, 'Opsi', false)")
            .bind(Uuid::now_v7())
            .bind(qid)
            .bind(pos)
            .execute(pool)
            .await
            .unwrap();
    }
    sqlx::query("UPDATE rooms SET question_count = question_count + 1 WHERE id = $1")
        .bind(room_id)
        .execute(pool)
        .await
        .unwrap();
    qid
}

async fn post(app: &TestApp, cookie: &str, path: &str) -> boemi_test_support::TestResponse {
    app.send(TestRequest::post(path).session(cookie)).await
}

async fn activate(app: &TestApp, cookie: &str, room_id: &str) -> boemi_test_support::TestResponse {
    post(
        app,
        cookie,
        &format!("/api/v1/teacher/rooms/{room_id}/activate"),
    )
    .await
}

static NISN_SEQ: AtomicU64 = AtomicU64::new(1);

/// A student with a running attempt that answered question 1 correctly.
async fn start_attempt(
    pool: &PgPool,
    app: &TestApp,
    room_id: &str,
    class_id: Uuid,
    username: &str,
) -> Uuid {
    let student = UserBuilder::new(Role::Student)
        .username(username)
        .nisn(&format!("{:010}", NISN_SEQ.fetch_add(1, Ordering::Relaxed)))
        .class_id(class_id)
        .insert(app)
        .await;
    let room: Uuid = room_id.parse().unwrap();
    let question_ids: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM questions WHERE room_id = $1 ORDER BY position")
            .bind(room)
            .fetch_all(pool)
            .await
            .unwrap();
    let correct_option: Uuid =
        sqlx::query_scalar("SELECT id FROM question_options WHERE question_id = $1 AND is_correct")
            .bind(question_ids[0])
            .fetch_one(pool)
            .await
            .unwrap();
    let attempt_id = Uuid::now_v7();
    let now = OffsetDateTime::now_utc();
    sqlx::query(
        "INSERT INTO attempts (id, room_id, student_id, class_id_snapshot, started_at, deadline_at, total_questions, question_order, option_order, active_session_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, '{}'::jsonb, $9)",
    )
    .bind(attempt_id)
    .bind(room)
    .bind(student.id)
    .bind(class_id)
    .bind(now)
    .bind(now + time::Duration::minutes(30))
    .bind(i32::try_from(question_ids.len()).unwrap())
    .bind(&question_ids)
    .bind(Uuid::now_v7())
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO attempt_answers (attempt_id, question_id, option_id, client_seq) VALUES ($1, $2, $3, 1)")
        .bind(attempt_id)
        .bind(question_ids[0])
        .bind(correct_option)
        .execute(pool)
        .await
        .unwrap();
    attempt_id
}

async fn audit_count(pool: &PgPool, action: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE action = $1")
        .bind(action)
        .fetch_one(pool)
        .await
        .unwrap()
}

// Role matrices are split across tests: each login counts against the
// 10/minute limiter of one TestApp.
#[tokio::test]
async fn only_teachers_reach_activate_and_deactivate() {
    let app = TestApp::spawn().await;
    let base = format!("/api/v1/teacher/rooms/{}", Uuid::now_v7());
    for action in ["activate", "deactivate"] {
        assert_role_matrix(
            &app,
            app.router(),
            Method::POST,
            &format!("{base}/{action}"),
            None,
            &[Role::Teacher],
        )
        .await;
    }
}

#[tokio::test]
async fn only_teachers_reach_close_and_duplicate() {
    let app = TestApp::spawn().await;
    let base = format!("/api/v1/teacher/rooms/{}", Uuid::now_v7());
    for action in ["close", "duplicate"] {
        assert_role_matrix(
            &app,
            app.router(),
            Method::POST,
            &format!("{base}/{action}"),
            None,
            &[Role::Teacher],
        )
        .await;
    }
}

#[tokio::test]
async fn activation_requires_questions_with_keys_then_locks_questions() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.akt").await;
    let room = create_room(&app, &t.cookie, t.subject_id, t.class_id).await;
    let id = room["id"].as_str().unwrap();

    // Empty room: ROOM_NOT_READY with a room-level problem.
    let res = activate(&app, &t.cookie, id).await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{:?}", res.json);
    assert_eq!(res.code(), Some("ROOM_NOT_READY"));
    assert_eq!(res.message(), Some("Belum ada soal"));
    let problems = res.json.as_ref().unwrap()["problems"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0]["problem"], "no_questions");
    assert_eq!(problems[0]["question_id"], Value::Null);

    // One good question + one keyless question: the keyless one is listed.
    add_question(&app, &t.cookie, id, question("Soal 1", 0)).await;
    let keyless = insert_keyless_question(app.pool(), id, 2).await;
    let res = activate(&app, &t.cookie, id).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("ROOM_NOT_READY"));
    let problems = res.json.as_ref().unwrap()["problems"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0]["question_id"], keyless.to_string());
    assert_eq!(problems[0]["position"], 2);
    assert_eq!(problems[0]["problem"], "no_key");
    assert_eq!(problems[0]["message"], "Soal 2 belum punya kunci jawaban");
    // Still a draft, nothing locked.
    let detail = app
        .send(TestRequest::get(&format!("/api/v1/teacher/rooms/{id}")).session(&t.cookie))
        .await;
    assert_eq!(detail.json.as_ref().unwrap()["status"], "draft");
    assert_eq!(detail.json.as_ref().unwrap()["questions_editable"], true);

    // Fix the key, activate.
    sqlx::query(
        "UPDATE question_options SET is_correct = true WHERE question_id = $1 AND position = 1",
    )
    .bind(keyless)
    .execute(app.pool())
    .await
    .unwrap();
    let res = activate(&app, &t.cookie, id).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.unwrap();
    assert_eq!(body["status"], "active");
    assert_eq!(body["questions_editable"], false);
    assert!(body["locked_at"].is_string());
    assert!(body["activated_at"].is_string());
    assert_eq!(body["question_count"], 2);
    assert_eq!(audit_count(app.pool(), "room.activated").await, 1);

    // Activating again: ROOM_LOCKED.
    let res = activate(&app, &t.cookie, id).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("ROOM_LOCKED"));
    assert_eq!(res.message(), Some("Room sudah aktif"));

    // FR-07: every question mutation is refused once active.
    let qpath = format!("/api/v1/teacher/rooms/{id}/questions");
    let first_q: Uuid =
        sqlx::query_scalar("SELECT id FROM questions WHERE room_id = $1 AND position = 1")
            .bind(id.parse::<Uuid>().unwrap())
            .fetch_one(app.pool())
            .await
            .unwrap();
    for req in [
        TestRequest::post(&qpath).json(question("Baru", 0)),
        TestRequest::patch(&format!("{qpath}/{first_q}")).json(question("Ubah", 1)),
        TestRequest::delete(&format!("{qpath}/{first_q}")),
        TestRequest::put(&format!("{qpath}/order"))
            .json(json!({ "question_ids": [first_q, keyless] })),
    ] {
        let res = app.send(req.session(&t.cookie)).await;
        assert_eq!(res.status, StatusCode::CONFLICT, "{:?}", res.json);
        assert_eq!(res.code(), Some("ROOM_LOCKED"));
    }
    // Settings too (S3 rule).
    let res = app
        .send(
            TestRequest::patch(&format!("/api/v1/teacher/rooms/{id}"))
                .session(&t.cookie)
                .json(json!({ "title": "Ganti" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("ROOM_LOCKED"));
}

#[tokio::test]
async fn activation_rejects_wrong_option_counts() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.opsi").await;
    let room = create_room(&app, &t.cookie, t.subject_id, t.class_id).await;
    let id = room["id"].as_str().unwrap();
    let q = add_question(&app, &t.cookie, id, question("Soal 1", 0)).await;
    // Drop two options via SQL: one option left, still has a key.
    sqlx::query("DELETE FROM question_options WHERE question_id = $1 AND position > 1")
        .bind(q["id"].as_str().unwrap().parse::<Uuid>().unwrap())
        .execute(app.pool())
        .await
        .unwrap();
    let res = activate(&app, &t.cookie, id).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("ROOM_NOT_READY"));
    let problems = &res.json.as_ref().unwrap()["problems"];
    assert_eq!(problems[0]["problem"], "too_few_options");
    assert_eq!(problems[0]["message"], "Soal 1 kurang dari 2 opsi");
}

#[tokio::test]
async fn deactivation_only_without_attempts_and_keeps_lock() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.deak").await;
    let room = create_room(&app, &t.cookie, t.subject_id, t.class_id).await;
    let id = room["id"].as_str().unwrap();
    let deactivate_path = format!("/api/v1/teacher/rooms/{id}/deactivate");

    // Draft: nothing to deactivate.
    let res = post(&app, &t.cookie, &deactivate_path).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("ROOM_LOCKED"));
    assert_eq!(res.message(), Some("Room belum diaktifkan"));

    add_question(&app, &t.cookie, id, question("Soal 1", 0)).await;
    let res = activate(&app, &t.cookie, id).await;
    assert_eq!(res.status, StatusCode::OK);
    let locked_at = res.json.unwrap()["locked_at"].clone();

    // No attempt yet: back to draft, lock kept (FR-07).
    let res = post(&app, &t.cookie, &deactivate_path).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.unwrap();
    assert_eq!(body["status"], "draft");
    assert_eq!(body["activated_at"], Value::Null);
    assert_eq!(body["locked_at"], locked_at);
    assert_eq!(body["questions_editable"], false);
    assert_eq!(audit_count(app.pool(), "room.deactivated").await, 1);

    // Re-activate: locked_at unchanged (first activation wins).
    let res = activate(&app, &t.cookie, id).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json.unwrap()["locked_at"], locked_at);

    // With an attempt: refused.
    start_attempt(app.pool(), &app, id, t.class_id, "siswa.deak").await;
    let res = post(&app, &t.cookie, &deactivate_path).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("ROOM_LOCKED"));
    assert_eq!(
        res.message(),
        Some(
            "Room sudah dikerjakan siswa, tidak bisa dikembalikan ke Draf. Tutup room atau duplikat."
        )
    );
    let status: String = sqlx::query_scalar("SELECT status::text FROM rooms WHERE id = $1")
        .bind(id.parse::<Uuid>().unwrap())
        .fetch_one(app.pool())
        .await
        .unwrap();
    assert_eq!(status, "active");
}

#[tokio::test]
async fn close_finalizes_running_attempts_once() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.tutup").await;
    let room = create_room(&app, &t.cookie, t.subject_id, t.class_id).await;
    let id = room["id"].as_str().unwrap();
    let close_path = format!("/api/v1/teacher/rooms/{id}/close");

    // Draft cannot be closed.
    let res = post(&app, &t.cookie, &close_path).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("ROOM_LOCKED"));
    assert_eq!(res.message(), Some("Room belum diaktifkan"));

    add_question(&app, &t.cookie, id, question("Soal 1", 0)).await;
    add_question(&app, &t.cookie, id, question("Soal 2", 1)).await;
    assert_eq!(activate(&app, &t.cookie, id).await.status, StatusCode::OK);
    let running = start_attempt(app.pool(), &app, id, t.class_id, "siswa.tutup1").await;
    let already = start_attempt(app.pool(), &app, id, t.class_id, "siswa.tutup2").await;
    sqlx::query("UPDATE attempts SET submitted_at = now(), submit_reason = 'manual', correct_count = 1, score = 50 WHERE id = $1")
        .bind(already)
        .execute(app.pool())
        .await
        .unwrap();

    let res = post(&app, &t.cookie, &close_path).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.unwrap();
    assert_eq!(body["attempts_finalized"], 1);
    assert_eq!(body["room"]["status"], "closed");
    assert!(body["room"]["closed_at"].is_string());
    assert_eq!(body["room"]["progress"]["submitted"], 2);
    // Average is visible once closed: (50 + 50) / 2.
    assert_eq!(body["room"]["average_score"], 50.0);

    let (submitted_at, reason, score): (Option<OffsetDateTime>, Option<String>, Option<i32>) =
        sqlx::query_as(
            "SELECT submitted_at, submit_reason::text, score FROM attempts WHERE id = $1",
        )
        .bind(running)
        .fetch_one(app.pool())
        .await
        .unwrap();
    assert!(submitted_at.is_some());
    assert_eq!(reason.as_deref(), Some("room_closed"));
    assert_eq!(score, Some(50), "1 benar dari 2 soal");
    // The manual submission is untouched.
    let reason: Option<String> =
        sqlx::query_scalar("SELECT submit_reason::text FROM attempts WHERE id = $1")
            .bind(already)
            .fetch_one(app.pool())
            .await
            .unwrap();
    assert_eq!(reason.as_deref(), Some("manual"));
    let cause: Option<String> = sqlx::query_scalar(
        "SELECT payload->>'cause' FROM audit_logs WHERE action = 'room.closed' AND entity_id = $1",
    )
    .bind(id)
    .fetch_one(app.pool())
    .await
    .unwrap();
    assert_eq!(cause.as_deref(), Some("teacher_closed"));

    // Closing again: ROOM_LOCKED, nothing re-finalized.
    let res = post(&app, &t.cookie, &close_path).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("ROOM_LOCKED"));
    assert_eq!(res.message(), Some("Room sudah ditutup"));
    assert_eq!(audit_count(app.pool(), "attempt.submitted").await, 1);
    // A closed room cannot be re-activated or deactivated.
    let res = activate(&app, &t.cookie, id).await;
    assert_eq!(res.code(), Some("ROOM_LOCKED"));
    assert_eq!(
        res.message(),
        Some("Room sudah ditutup dan tidak bisa diaktifkan lagi")
    );
    let res = post(
        &app,
        &t.cookie,
        &format!("/api/v1/teacher/rooms/{id}/deactivate"),
    )
    .await;
    assert_eq!(res.code(), Some("ROOM_LOCKED"));
}

#[tokio::test]
async fn closing_a_big_room_finalizes_in_batches_and_the_job_finishes_the_rest() {
    // `docs/TRD.md` 6.7 with a batch of 2 instead of 500: the room is closed
    // at once, two attempts end inline, the third is left to the background
    // job, which finalizes it exactly once.
    use boemi_api::services::attempts::{close_room_with_limit, finalize_closed_rooms};

    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.besar").await;
    let room = create_room(&app, &t.cookie, t.subject_id, t.class_id).await;
    let id = room["id"].as_str().unwrap();
    add_question(&app, &t.cookie, id, question("Soal 1", 0)).await;
    add_question(&app, &t.cookie, id, question("Soal 2", 1)).await;
    assert_eq!(activate(&app, &t.cookie, id).await.status, StatusCode::OK);
    let mut ids = Vec::new();
    for n in 1..=3 {
        ids.push(start_attempt(app.pool(), &app, id, t.class_id, &format!("siswa.besar{n}")).await);
    }
    let room_id: Uuid = id.parse().unwrap();
    let now = OffsetDateTime::now_utc();

    let mut tx = app.pool().begin().await.unwrap();
    let outcome = close_room_with_limit(&mut tx, room_id, Some(t.teacher_id), "test", now, 2)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!((outcome.finalized, outcome.pending), (2, 1));
    let status: String = sqlx::query_scalar("SELECT status::text FROM rooms WHERE id = $1")
        .bind(room_id)
        .fetch_one(app.pool())
        .await
        .unwrap();
    assert_eq!(status, "closed", "room sudah Ditutup walau ada sisa");
    let open: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM attempts WHERE room_id = $1 AND submitted_at IS NULL",
    )
    .bind(room_id)
    .fetch_one(app.pool())
    .await
    .unwrap();
    assert_eq!(open, 1);
    let pending: Option<String> = sqlx::query_scalar(
        "SELECT payload->>'attempts_pending' FROM audit_logs WHERE action = 'room.closed' AND entity_id = $1",
    )
    .bind(id)
    .fetch_one(app.pool())
    .await
    .unwrap();
    assert_eq!(pending.as_deref(), Some("1"));

    // The remainder job (also run by every sweeper tick).
    assert_eq!(finalize_closed_rooms(app.pool(), now).await.unwrap(), 1);
    assert_eq!(
        finalize_closed_rooms(app.pool(), now).await.unwrap(),
        0,
        "idempoten"
    );
    let reasons: Vec<String> = sqlx::query_scalar(
        "SELECT submit_reason::text FROM attempts WHERE room_id = $1 ORDER BY started_at",
    )
    .bind(room_id)
    .fetch_all(app.pool())
    .await
    .unwrap();
    assert_eq!(reasons, ["room_closed", "room_closed", "room_closed"]);
    assert_eq!(audit_count(app.pool(), "attempt.submitted").await, 3);
    // The teacher endpoint reports the closed room with every attempt scored.
    let res = app
        .send(TestRequest::get(&format!("/api/v1/teacher/rooms/{id}")).session(&t.cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json.unwrap()["progress"]["submitted"], 3);
}

#[tokio::test]
async fn duplicate_copies_questions_into_a_new_draft() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.dup").await;
    let room = create_room(&app, &t.cookie, t.subject_id, t.class_id).await;
    let id = room["id"].as_str().unwrap();
    add_question(&app, &t.cookie, id, question("Soal 1", 2)).await;
    // Second question with an image key on the question and an option.
    let image_key = "questions/dup-test";
    sqlx::query("INSERT INTO images (key, kind, thumb_key, width, height, bytes, uploaded_by) VALUES ($1, 'question', 'questions/dup-test-thumb', 10, 10, 100, $2)")
        .bind(image_key)
        .bind(t.teacher_id)
        .execute(app.pool())
        .await
        .unwrap();
    add_question(
        &app,
        &t.cookie,
        id,
        json!({
            "body": "Soal 2",
            "image_key": image_key,
            "options": [
                { "body": "A", "is_correct": true },
                { "image_key": image_key, "is_correct": false },
            ]
        }),
    )
    .await;
    assert_eq!(activate(&app, &t.cookie, id).await.status, StatusCode::OK);

    let res = post(
        &app,
        &t.cookie,
        &format!("/api/v1/teacher/rooms/{id}/duplicate"),
    )
    .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let copy = res.json.unwrap();
    let copy_id = copy["id"].as_str().unwrap();
    assert_ne!(copy_id, id);
    assert_ne!(copy["code"], room["code"]);
    assert_eq!(copy["code"].as_str().unwrap().len(), 6);
    assert_eq!(
        copy["link"],
        format!("/r/{}", copy["code"].as_str().unwrap())
    );
    assert_eq!(copy["status"], "draft");
    assert_eq!(copy["title"], "UH Aktivasi (salinan)");
    assert_eq!(copy["locked_at"], Value::Null);
    assert_eq!(copy["questions_editable"], true);
    assert_eq!(copy["question_count"], 2);
    assert_eq!(copy["subject"]["id"], t.subject_id.to_string());
    assert_eq!(copy["target_classes"][0]["id"], t.class_id.to_string());
    assert_eq!(copy["duration_minutes"], 30);
    assert_eq!(copy["shuffle_questions"], true);
    assert_eq!(copy["progress"]["started"], 0);

    // Questions, options, keys and images are equal, ids are new.
    let src = app
        .send(TestRequest::get(&format!("/api/v1/teacher/rooms/{id}/questions")).session(&t.cookie))
        .await;
    let dst = app
        .send(
            TestRequest::get(&format!("/api/v1/teacher/rooms/{copy_id}/questions"))
                .session(&t.cookie),
        )
        .await;
    assert_eq!(dst.status, StatusCode::OK);
    let src_items = src.json.unwrap()["items"].as_array().unwrap().clone();
    let dst_json = dst.json.unwrap();
    assert_eq!(dst_json["questions_editable"], true);
    let dst_items = dst_json["items"].as_array().unwrap().clone();
    assert_eq!(src_items.len(), dst_items.len());
    for (s, d) in src_items.iter().zip(&dst_items) {
        assert_ne!(s["id"], d["id"]);
        assert_eq!(s["position"], d["position"]);
        assert_eq!(s["body"], d["body"]);
        assert_eq!(s["image_key"], d["image_key"]);
        let so = s["options"].as_array().unwrap();
        let dopt = d["options"].as_array().unwrap();
        assert_eq!(so.len(), dopt.len());
        for (a, b) in so.iter().zip(dopt) {
            assert_ne!(a["id"], b["id"]);
            assert_eq!(a["position"], b["position"]);
            assert_eq!(a["body"], b["body"]);
            assert_eq!(a["image_key"], b["image_key"]);
            assert_eq!(a["is_correct"], b["is_correct"]);
        }
    }
    // The copy's preview never leaks keys.
    let preview = app
        .send(
            TestRequest::get(&format!("/api/v1/teacher/rooms/{copy_id}/preview"))
                .session(&t.cookie),
        )
        .await;
    assert_eq!(preview.status, StatusCode::OK);
    assert!(!String::from_utf8_lossy(&preview.bytes).contains("is_correct"));

    // Source is untouched and still active.
    let source = app
        .send(TestRequest::get(&format!("/api/v1/teacher/rooms/{id}")).session(&t.cookie))
        .await;
    assert_eq!(source.json.as_ref().unwrap()["status"], "active");
    assert_eq!(source.json.as_ref().unwrap()["question_count"], 2);
    assert_eq!(audit_count(app.pool(), "room.duplicated").await, 1);

    // The copy can be edited and activated on its own.
    let dq = dst_items[0]["id"].as_str().unwrap();
    let res = app
        .send(
            TestRequest::delete(&format!("/api/v1/teacher/rooms/{copy_id}/questions/{dq}"))
                .session(&t.cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert_eq!(
        activate(&app, &t.cookie, copy_id).await.status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn status_endpoints_enforce_ownership() {
    let app = TestApp::spawn().await;
    let a = teacher_with_assignment(&app, "guru.own1").await;
    let b = teacher_with_assignment(&app, "guru.own2").await;
    let room = create_room(&app, &a.cookie, a.subject_id, a.class_id).await;
    let id = room["id"].as_str().unwrap();
    for action in ["activate", "deactivate", "close", "duplicate"] {
        let res = post(
            &app,
            &b.cookie,
            &format!("/api/v1/teacher/rooms/{id}/{action}"),
        )
        .await;
        assert_eq!(
            res.status,
            StatusCode::FORBIDDEN,
            "{action}: {:?}",
            res.json
        );
        assert_eq!(res.code(), Some("FORBIDDEN"));
        let res = post(
            &app,
            &b.cookie,
            &format!("/api/v1/teacher/rooms/{}/{action}", Uuid::now_v7()),
        )
        .await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{action}");
        assert_eq!(res.code(), Some("NOT_FOUND"));
    }
    // Still a draft owned by A.
    let detail = app
        .send(TestRequest::get(&format!("/api/v1/teacher/rooms/{id}")).session(&a.cookie))
        .await;
    assert_eq!(detail.json.as_ref().unwrap()["status"], "draft");
}
