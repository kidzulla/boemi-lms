//! S5: `/student/rooms/{code}`, `/student/rooms/{code}/attempt`,
//! `/student/attempts/{id}/{answers,submit,state}` (FR-16–FR-27, ADR-03,
//! ADR-05, ADR-06, `docs/TRD.md` 6.2–6.6): identical `ROOM_UNAVAILABLE`,
//! server-side times, stored per-student order, idempotent autosave, submit
//! through `finalize_attempt`, and the never-leak rules for keys and scores.

use std::sync::atomic::{AtomicU64, Ordering};

use axum::http::{Method, StatusCode};
use boemi_domain::auth::Role;
use boemi_test_support::{
    TeacherFixture, TestApp, TestRequest, TestResponse, UserBuilder, assert_role_matrix,
    seed_class, teacher_with_assignment,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

static NISN_SEQ: AtomicU64 = AtomicU64::new(1);

struct RoomFixture {
    teacher: TeacherFixture,
    id: String,
    code: String,
}

/// Teacher + room with `n` three-option questions (key = option index
/// `i % 3`), activated unless `activate` is false.
async fn room_with_questions(
    app: &TestApp,
    n: usize,
    shuffle: bool,
    activate: bool,
) -> RoomFixture {
    let teacher = teacher_with_assignment(app, "guru.s5").await;
    let res = app
        .send(
            TestRequest::post("/api/v1/teacher/rooms")
                .session(&teacher.cookie)
                .json(json!({
                    "title": "UH Siswa",
                    "subject_id": teacher.subject_id,
                    "target_class_ids": [teacher.class_id],
                    "duration_minutes": 30,
                    "shuffle_questions": shuffle,
                    "shuffle_options": shuffle,
                })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let room = res.json.unwrap();
    let id = room["id"].as_str().unwrap().to_owned();
    let code = room["code"].as_str().unwrap().to_owned();
    for i in 0..n {
        let correct = i % 3;
        let res = app
            .send(
                TestRequest::post(&format!("/api/v1/teacher/rooms/{id}/questions"))
                    .session(&teacher.cookie)
                    .json(json!({
                        "body": format!("Soal {}", i + 1),
                        "options": [
                            { "body": "A", "is_correct": correct == 0 },
                            { "body": "B", "is_correct": correct == 1 },
                            { "body": "C", "is_correct": correct == 2 },
                        ]
                    })),
            )
            .await;
        assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    }
    if activate {
        let res = app
            .send(
                TestRequest::post(&format!("/api/v1/teacher/rooms/{id}/activate"))
                    .session(&teacher.cookie),
            )
            .await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    }
    RoomFixture { teacher, id, code }
}

/// Logged-in student in `class_id` (any class may enter, ADR-06).
async fn student(app: &TestApp, username: &str, class_id: Uuid) -> String {
    UserBuilder::new(Role::Student)
        .username(username)
        .nisn(&format!("{:010}", NISN_SEQ.fetch_add(1, Ordering::Relaxed)))
        .class_id(class_id)
        .insert(app)
        .await;
    app.login(username, boemi_test_support::DEFAULT_PASSWORD)
        .await
}

async fn room_info(app: &TestApp, cookie: &str, code: &str) -> TestResponse {
    app.send(TestRequest::get(&format!("/api/v1/student/rooms/{code}")).session(cookie))
        .await
}

async fn start(app: &TestApp, cookie: &str, code: &str) -> TestResponse {
    app.send(TestRequest::post(&format!("/api/v1/student/rooms/{code}/attempt")).session(cookie))
        .await
}

/// The newest `session_id` of an attempt, as the page that last called
/// `POST …/attempt` holds it. S6 rejects every other value
/// (`SESSION_TAKEN_OVER`), so the attempt-level helpers always send it.
async fn active_session(app: &TestApp, attempt_id: &str) -> String {
    let Ok(id) = attempt_id.parse::<Uuid>() else {
        return Uuid::now_v7().to_string();
    };
    sqlx::query_scalar::<_, Uuid>("SELECT active_session_id FROM attempts WHERE id = $1")
        .bind(id)
        .fetch_optional(app.pool())
        .await
        .unwrap()
        .unwrap_or_else(Uuid::now_v7)
        .to_string()
}

async fn save(
    app: &TestApp,
    cookie: &str,
    attempt_id: &str,
    qid: &str,
    option_id: &str,
    seq: i64,
) -> TestResponse {
    // Stay under the 5/s autosave limiter (its own test sends faster).
    tokio::time::sleep(std::time::Duration::from_millis(210)).await;
    let session = active_session(app, attempt_id).await;
    app.send(
        TestRequest::put(&format!(
            "/api/v1/student/attempts/{attempt_id}/answers/{qid}"
        ))
        .session(cookie)
        .header("x-attempt-session", &session)
        .json(json!({ "option_id": option_id, "client_seq": seq })),
    )
    .await
}

async fn submit(app: &TestApp, cookie: &str, attempt_id: &str) -> TestResponse {
    let session = active_session(app, attempt_id).await;
    app.send(
        TestRequest::post(&format!("/api/v1/student/attempts/{attempt_id}/submit"))
            .session(cookie)
            .header("x-attempt-session", &session),
    )
    .await
}

async fn state(app: &TestApp, cookie: &str, attempt_id: &str) -> TestResponse {
    let session = active_session(app, attempt_id).await;
    app.send(
        TestRequest::get(&format!("/api/v1/student/attempts/{attempt_id}/state"))
            .session(cookie)
            .header("x-attempt-session", &session),
    )
    .await
}

fn ts(v: &Value, key: &str) -> OffsetDateTime {
    OffsetDateTime::parse(v[key].as_str().unwrap_or_default(), &Rfc3339)
        .unwrap_or_else(|_| panic!("{key} bukan RFC 3339: {:?}", v[key]))
}

fn attempt_id(body: &Value) -> String {
    body["attempt_id"].as_str().unwrap().to_owned()
}

/// First (question id, option id) pair as the student sees it.
fn first_choice(body: &Value) -> (String, String) {
    let q = &body["questions"][0];
    (
        q["id"].as_str().unwrap().to_owned(),
        q["options"][0]["id"].as_str().unwrap().to_owned(),
    )
}

async fn correct_option(pool: &PgPool, question_id: &str) -> String {
    let qid: Uuid = question_id.parse().unwrap();
    let id: Uuid =
        sqlx::query_scalar("SELECT id FROM question_options WHERE question_id = $1 AND is_correct")
            .bind(qid)
            .fetch_one(pool)
            .await
            .unwrap();
    id.to_string()
}

async fn audit_count(pool: &PgPool, action: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE action = $1")
        .bind(action)
        .fetch_one(pool)
        .await
        .unwrap()
}

fn assert_no_leak(res: &TestResponse, what: &str) {
    let text = String::from_utf8_lossy(&res.bytes);
    for forbidden in ["is_correct", "\"score\"", "correct_count"] {
        assert!(
            !text.contains(forbidden),
            "{what} membocorkan `{forbidden}`: {text}"
        );
    }
}

// ---------- role matrix ----------

#[tokio::test]
async fn only_students_reach_room_endpoints() {
    let app = TestApp::spawn().await;
    let room = room_with_questions(&app, 2, false, true).await;
    let router = app.router();
    let code = room.code.clone();
    assert_role_matrix(
        &app,
        router.clone(),
        Method::GET,
        &format!("/api/v1/student/rooms/{code}"),
        None,
        &[Role::Student],
    )
    .await;
    assert_role_matrix(
        &app,
        router.clone(),
        Method::POST,
        &format!("/api/v1/student/rooms/{code}/attempt"),
        None,
        &[Role::Student],
    )
    .await;
    // Random ids: the student gets 404 (not 401/403), which is what the
    // matrix checks; ownership is covered below.
    assert_role_matrix(
        &app,
        router,
        Method::PUT,
        &format!(
            "/api/v1/student/attempts/{}/answers/{}",
            Uuid::now_v7(),
            Uuid::now_v7()
        ),
        Some(json!({ "option_id": Uuid::now_v7(), "client_seq": 1 })),
        &[Role::Student],
    )
    .await;
}

#[tokio::test]
async fn only_students_reach_submit_and_state() {
    let app = TestApp::spawn().await;
    let router = app.router();
    assert_role_matrix(
        &app,
        router.clone(),
        Method::POST,
        &format!("/api/v1/student/attempts/{}/submit", Uuid::now_v7()),
        None,
        &[Role::Student],
    )
    .await;
    assert_role_matrix(
        &app,
        router,
        Method::GET,
        &format!("/api/v1/student/attempts/{}/state", Uuid::now_v7()),
        None,
        &[Role::Student],
    )
    .await;
}

// ---------- room validity (FR-18–FR-20, ADR-06) ----------

#[tokio::test]
async fn invalid_rooms_answer_an_identical_404() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let active = room_with_questions(&app, 3, false, true).await;
    // Draft room of the same teacher.
    let draft = app
        .send(
            TestRequest::post("/api/v1/teacher/rooms")
                .session(&active.teacher.cookie)
                .json(json!({
                    "title": "Draf",
                    "subject_id": active.teacher.subject_id,
                    "duration_minutes": 10,
                })),
        )
        .await
        .json
        .unwrap();
    let draft_code = draft["code"].as_str().unwrap();
    // A student from a class that is not a target class (ADR-06).
    let other_class = seed_class(&app, "Kelas Lain", "2026/2027").await;
    let cookie = student(&app, "siswa.luar", other_class).await;

    let mut bodies = Vec::new();
    for code in [draft_code, "ZZZZZZ", "abc", "AB7XY2-"] {
        let res = room_info(&app, &cookie, code).await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "kode `{code}`");
        assert_eq!(res.code(), Some("ROOM_UNAVAILABLE"), "kode `{code}`");
        assert_eq!(res.message(), Some("Room tidak tersedia"));
        bodies.push(res.bytes.clone());
        let res = start(&app, &cookie, code).await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "kode `{code}`");
        bodies.push(res.bytes.clone());
    }
    assert!(
        bodies.windows(2).all(|w| w[0] == w[1]),
        "body 404 harus identik apa pun sebabnya"
    );

    // Active room: lowercase code also works; info has no attempt yet.
    let res = room_info(&app, &cookie, &active.code.to_lowercase()).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let info = res.json.unwrap();
    assert_eq!(info["code"], active.code);
    assert_eq!(info["title"], "UH Siswa");
    assert_eq!(info["question_count"], 3);
    assert_eq!(info["duration_minutes"], 30);
    assert_eq!(info["attempt_in_progress"], false);
    assert!(info["deadline_at"].is_null());
    assert!(info["server_now"].is_string());
    assert_eq!(info["teacher_name"], "Akun teacher");

    // Closed room → the same 404.
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/teacher/rooms/{}/close", active.id))
                .session(&active.teacher.cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let res = room_info(&app, &cookie, &active.code).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.bytes, bodies[0]);
}

#[tokio::test]
async fn room_lookup_is_rate_limited_per_student() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let room = room_with_questions(&app, 1, false, true).await;
    let cookie = student(&app, "siswa.cepat", room.teacher.class_id).await;
    let router = app.router();
    let mut statuses = Vec::new();
    for _ in 0..21 {
        let res = app
            .send_via(
                router.clone(),
                TestRequest::get(&format!("/api/v1/student/rooms/{}", room.code)).session(&cookie),
            )
            .await;
        statuses.push(res.status);
    }
    assert!(
        statuses[..20].iter().all(|s| *s == StatusCode::OK),
        "{statuses:?}"
    );
    assert_eq!(statuses[20], StatusCode::TOO_MANY_REQUESTS);
}

// ---------- start / resume (FR-04, FR-21, PRD 8.2) ----------

#[tokio::test]
async fn start_uses_server_time_and_keeps_the_shuffled_order_on_resume() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let room = room_with_questions(&app, 30, true, true).await;
    let cookie = student(&app, "siswa.acak", room.teacher.class_id).await;

    let before = OffsetDateTime::now_utc();
    let res = start(&app, &cookie, &room.code).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_no_leak(&res, "POST attempt");
    let first = res.json.unwrap();
    let after = OffsetDateTime::now_utc();

    let started = ts(&first, "started_at");
    let deadline = ts(&first, "deadline_at");
    let server_now = ts(&first, "server_now");
    assert!(started >= before - time::Duration::seconds(1) && started <= after);
    assert_eq!(deadline - started, time::Duration::minutes(30));
    assert!(server_now >= started);
    assert_eq!(first["room"]["attempt_in_progress"], true);
    assert_eq!(first["answers"].as_array().unwrap().len(), 0);
    assert!(first["session_id"].is_string());
    let expires = ts(&first, "image_urls_expire_at");
    assert_eq!(expires - server_now, time::Duration::minutes(15));

    // Stored order is a permutation of the teacher's order, and differs.
    let questions = first["questions"].as_array().unwrap();
    assert_eq!(questions.len(), 30);
    let numbers: Vec<u64> = questions
        .iter()
        .map(|q| q["number"].as_u64().unwrap())
        .collect();
    assert_eq!(numbers, (1..=30).collect::<Vec<_>>(), "nomor tampilan 1..n");
    let bodies: Vec<&str> = questions
        .iter()
        .map(|q| q["body"].as_str().unwrap())
        .collect();
    let teacher_order: Vec<String> = (1..=30).map(|i| format!("Soal {i}")).collect();
    let mut sorted: Vec<&str> = bodies.clone();
    sorted.sort_by_key(|b| b[5..].parse::<u32>().unwrap());
    assert_eq!(
        sorted,
        teacher_order.iter().map(String::as_str).collect::<Vec<_>>()
    );
    assert_ne!(
        bodies,
        teacher_order.iter().map(String::as_str).collect::<Vec<_>>()
    );
    let option_bodies: Vec<Vec<&str>> = questions
        .iter()
        .map(|q| {
            q["options"]
                .as_array()
                .unwrap()
                .iter()
                .map(|o| o["body"].as_str().unwrap())
                .collect()
        })
        .collect();
    assert!(option_bodies.iter().all(|o| {
        let mut s = o.clone();
        s.sort_unstable();
        s == ["A", "B", "C"]
    }));
    assert!(
        option_bodies.iter().any(|o| *o != ["A", "B", "C"]),
        "opsi harus ikut diacak"
    );

    // Save one answer, then resume: same order, answer included, new session.
    let (qid, oid) = first_choice(&first);
    let id = attempt_id(&first);
    let res = save(&app, &cookie, &id, &qid, &oid, 1).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);

    let res = start(&app, &cookie, &room.code).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let second = res.json.unwrap();
    assert_eq!(second["attempt_id"], first["attempt_id"]);
    assert_eq!(second["started_at"], first["started_at"]);
    assert_eq!(second["deadline_at"], first["deadline_at"]);
    assert_eq!(
        second["questions"], first["questions"],
        "urutan konsisten saat lanjut"
    );
    assert_eq!(
        second["answers"],
        json!([{ "question_id": qid, "option_id": oid, "client_seq": 1 }])
    );
    assert_ne!(second["session_id"], first["session_id"]);
    let stored: Uuid = sqlx::query_scalar("SELECT active_session_id FROM attempts WHERE id = $1")
        .bind(id.parse::<Uuid>().unwrap())
        .fetch_one(app.pool())
        .await
        .unwrap();
    assert_eq!(stored.to_string(), second["session_id"]);

    // Info page now says "Lanjutkan".
    let res = room_info(&app, &cookie, &room.code).await;
    assert_eq!(res.status, StatusCode::OK);
    let info = res.json.unwrap();
    assert_eq!(info["attempt_in_progress"], true);
    assert_eq!(info["deadline_at"], first["deadline_at"]);

    assert_eq!(audit_count(app.pool(), "attempt.started").await, 1);
    assert_eq!(audit_count(app.pool(), "attempt.resumed").await, 1);
}

#[tokio::test]
async fn without_shuffle_the_student_sees_the_teacher_order() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let room = room_with_questions(&app, 5, false, true).await;
    let cookie = student(&app, "siswa.urut", room.teacher.class_id).await;
    let res = start(&app, &cookie, &room.code).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.unwrap();
    let bodies: Vec<&str> = body["questions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["body"].as_str().unwrap())
        .collect();
    assert_eq!(bodies, ["Soal 1", "Soal 2", "Soal 3", "Soal 4", "Soal 5"]);
    for q in body["questions"].as_array().unwrap() {
        let opts: Vec<&str> = q["options"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["body"].as_str().unwrap())
            .collect();
        assert_eq!(opts, ["A", "B", "C"]);
    }
}

// ---------- autosave (FR-23, docs/TRD.md 6.3) ----------

#[tokio::test]
async fn autosave_is_idempotent_and_validated() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let room = room_with_questions(&app, 3, false, true).await;
    let cookie = student(&app, "siswa.simpan", room.teacher.class_id).await;
    let body = start(&app, &cookie, &room.code).await.json.unwrap();
    let id = attempt_id(&body);
    let q1 = &body["questions"][0];
    let q2 = &body["questions"][1];
    let qid = q1["id"].as_str().unwrap();
    let opt_a = q1["options"][0]["id"].as_str().unwrap();
    let opt_b = q1["options"][1]["id"].as_str().unwrap();
    let foreign = q2["options"][0]["id"].as_str().unwrap();

    let res = save(&app, &cookie, &id, qid, opt_a, 5).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let saved = res.json.unwrap();
    assert_eq!(saved["applied"], true);
    assert_eq!(saved["option_id"], opt_a);
    assert_eq!(saved["client_seq"], 5);

    // A late, older save does not overwrite the newer one.
    let res = save(&app, &cookie, &id, qid, opt_b, 3).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let ignored = res.json.unwrap();
    assert_eq!(ignored["applied"], false);
    assert_eq!(
        ignored["option_id"], opt_a,
        "opsi tersimpan tetap yang lama"
    );
    assert_eq!(ignored["client_seq"], 5);
    let (stored_opt, stored_seq): (Uuid, i64) = sqlx::query_as(
        "SELECT option_id, client_seq FROM attempt_answers WHERE attempt_id = $1 AND question_id = $2",
    )
    .bind(id.parse::<Uuid>().unwrap())
    .bind(qid.parse::<Uuid>().unwrap())
    .fetch_one(app.pool())
    .await
    .unwrap();
    assert_eq!(stored_opt.to_string(), opt_a);
    assert_eq!(stored_seq, 5);

    // A newer save changes the answer.
    let res = save(&app, &cookie, &id, qid, opt_b, 6).await;
    assert_eq!(res.json.unwrap()["applied"], true);
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM attempt_answers WHERE attempt_id = $1")
            .bind(id.parse::<Uuid>().unwrap())
            .fetch_one(app.pool())
            .await
            .unwrap();
    assert_eq!(count, 1, "upsert, bukan baris baru");
    assert_eq!(audit_count(app.pool(), "attempt.answer_saved").await, 2);

    // Validation: option of another question, unknown question, seq < 1.
    let res = save(&app, &cookie, &id, qid, foreign, 7).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("option_id"),
        Some("Opsi tidak termasuk soal ini")
    );
    let res = save(&app, &cookie, &id, &Uuid::now_v7().to_string(), opt_a, 7).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let res = save(&app, &cookie, &id, qid, opt_a, 0).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(res.field_message("client_seq").is_some());

    // Ownership: another student → 403, unknown attempt → 404.
    let other = student(&app, "siswa.lain", room.teacher.class_id).await;
    let res = save(&app, &other, &id, qid, opt_a, 8).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(res.code(), Some("FORBIDDEN"));
    let res = state(&app, &other, &id).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = save(&app, &cookie, &Uuid::now_v7().to_string(), qid, opt_a, 8).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.code(), Some("NOT_FOUND"));
}

#[tokio::test]
async fn autosave_is_rate_limited_per_attempt() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let room = room_with_questions(&app, 1, false, true).await;
    let cookie = student(&app, "siswa.spam", room.teacher.class_id).await;
    let body = start(&app, &cookie, &room.code).await.json.unwrap();
    let id = attempt_id(&body);
    let (qid, oid) = first_choice(&body);
    let session = body["session_id"].as_str().unwrap().to_owned();
    let router = app.router();
    let mut statuses = Vec::new();
    for seq in 1..=6 {
        let res = app
            .send_via(
                router.clone(),
                TestRequest::put(&format!("/api/v1/student/attempts/{id}/answers/{qid}"))
                    .session(&cookie)
                    .header("x-attempt-session", &session)
                    .json(json!({ "option_id": oid, "client_seq": seq })),
            )
            .await;
        statuses.push((res.status, res.code().map(str::to_owned)));
    }
    assert!(
        statuses[..5].iter().all(|(s, _)| *s == StatusCode::OK),
        "{statuses:?}"
    );
    assert_eq!(statuses[5].0, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(statuses[5].1.as_deref(), Some("RATE_LIMITED"));
}

// ---------- submit (FR-25, FR-28–FR-30) ----------

#[tokio::test]
async fn submit_scores_on_the_server_and_never_returns_the_score() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let room = room_with_questions(&app, 3, false, true).await;
    let cookie = student(&app, "siswa.kirim", room.teacher.class_id).await;
    let body = start(&app, &cookie, &room.code).await.json.unwrap();
    let id = attempt_id(&body);
    let questions = body["questions"].as_array().unwrap();

    // Two correct answers, the third left blank (counts as wrong, FR-28).
    for q in &questions[..2] {
        let qid = q["id"].as_str().unwrap();
        let key = correct_option(app.pool(), qid).await;
        let res = save(&app, &cookie, &id, qid, &key, 1).await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    }

    let res = state(&app, &cookie, &id).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_no_leak(&res, "GET state");
    let st = res.json.unwrap();
    assert_eq!(st["status"], "in_progress");
    assert_eq!(st["answered_count"], 2);
    assert_eq!(st["total_questions"], 3);
    assert!(st["submit_reason"].is_null());

    let res = submit(&app, &cookie, &id).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_no_leak(&res, "POST submit");
    let sub = res.json.unwrap();
    assert_eq!(sub["submit_reason"], "manual");
    assert_eq!(sub["answered_count"], 2);
    assert_eq!(sub["total_questions"], 3);
    assert!(sub["submitted_at"].is_string());

    let (score, correct, reason): (i32, i32, String) = sqlx::query_as(
        "SELECT score, correct_count, submit_reason::text FROM attempts WHERE id = $1",
    )
    .bind(id.parse::<Uuid>().unwrap())
    .fetch_one(app.pool())
    .await
    .unwrap();
    assert_eq!((score, correct, reason.as_str()), (67, 2, "manual"));
    assert_eq!(audit_count(app.pool(), "attempt.submitted").await, 1);

    // Everything after submit is ATTEMPT_SUBMITTED with the reason.
    let res = submit(&app, &cookie, &id).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("ATTEMPT_SUBMITTED"));
    assert_eq!(res.json.as_ref().unwrap()["submit_reason"], "manual");
    let (qid, oid) = first_choice(&body);
    let res = save(&app, &cookie, &id, &qid, &oid, 9).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("ATTEMPT_SUBMITTED"));
    assert_eq!(res.json.as_ref().unwrap()["submit_reason"], "manual");
    let res = state(&app, &cookie, &id).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_no_leak(&res, "GET state setelah submit");
    let st = res.json.unwrap();
    assert_eq!(st["status"], "submitted");
    assert_eq!(st["submit_reason"], "manual");

    // Room level: ALREADY_SUBMITTED on both the info page and start.
    let res = room_info(&app, &cookie, &room.code).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("ALREADY_SUBMITTED"));
    assert_eq!(res.message(), Some("Kamu sudah mengerjakan ujian ini"));
    assert_no_leak(&res, "GET room setelah submit");
    let res = start(&app, &cookie, &room.code).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("ALREADY_SUBMITTED"));
    assert_eq!(
        audit_count(app.pool(), "attempt.submitted").await,
        1,
        "idempoten"
    );
}

// ---------- deadline (docs/TRD.md 6.6) & close (6.7) ----------

async fn backdate_deadline(pool: &PgPool, attempt_id: &str, seconds: i64) {
    sqlx::query(
        "UPDATE attempts SET deadline_at = now() - make_interval(secs => $2) WHERE id = $1",
    )
    .bind(attempt_id.parse::<Uuid>().unwrap())
    .bind(seconds as f64)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn passed_deadline_ends_the_attempt_with_time_up() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let room = room_with_questions(&app, 2, false, true).await;

    // Student 1: the state poll discovers the deadline has passed.
    let cookie = student(&app, "siswa.telat", room.teacher.class_id).await;
    let body = start(&app, &cookie, &room.code).await.json.unwrap();
    let id = attempt_id(&body);
    backdate_deadline(app.pool(), &id, 10).await;
    let res = state(&app, &cookie, &id).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let st = res.json.unwrap();
    assert_eq!(st["status"], "submitted");
    assert_eq!(st["submit_reason"], "time_up");
    let (qid, oid) = first_choice(&body);
    let res = save(&app, &cookie, &id, &qid, &oid, 2).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("ATTEMPT_SUBMITTED"));
    assert_eq!(res.json.as_ref().unwrap()["submit_reason"], "time_up");

    // Student 2: coming back via the link after time ran out.
    let cookie = student(&app, "siswa.kembali", room.teacher.class_id).await;
    let body = start(&app, &cookie, &room.code).await.json.unwrap();
    let id = attempt_id(&body);
    backdate_deadline(app.pool(), &id, 10).await;
    let res = start(&app, &cookie, &room.code).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("ALREADY_SUBMITTED"));
    let reason: String =
        sqlx::query_scalar("SELECT submit_reason::text FROM attempts WHERE id = $1")
            .bind(id.parse::<Uuid>().unwrap())
            .fetch_one(app.pool())
            .await
            .unwrap();
    assert_eq!(reason, "time_up");

    // Student 3: presses Kirim after the grace period → recorded as time_up.
    let cookie = student(&app, "siswa.mepet", room.teacher.class_id).await;
    let body = start(&app, &cookie, &room.code).await.json.unwrap();
    let id = attempt_id(&body);
    backdate_deadline(app.pool(), &id, 5).await;
    let res = submit(&app, &cookie, &id).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.json.unwrap()["submit_reason"], "time_up");
}

#[tokio::test]
async fn closing_the_room_ends_running_attempts_with_room_closed() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let room = room_with_questions(&app, 2, false, true).await;
    let cookie = student(&app, "siswa.tutup", room.teacher.class_id).await;
    let body = start(&app, &cookie, &room.code).await.json.unwrap();
    let id = attempt_id(&body);

    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/teacher/rooms/{}/close", room.id))
                .session(&room.teacher.cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.json.unwrap()["attempts_finalized"], 1);

    let res = state(&app, &cookie, &id).await;
    assert_eq!(res.status, StatusCode::OK);
    let st = res.json.unwrap();
    assert_eq!(st["status"], "submitted");
    assert_eq!(st["submit_reason"], "room_closed");
    let res = submit(&app, &cookie, &id).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.json.as_ref().unwrap()["submit_reason"], "room_closed");
    let res = room_info(&app, &cookie, &room.code).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.code(), Some("ROOM_UNAVAILABLE"));
}
