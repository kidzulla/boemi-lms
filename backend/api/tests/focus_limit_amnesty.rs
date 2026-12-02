//! S15: focus-violation limit per room and amnesty (`docs/TRD.md` 5, 6.13,
//! 14 S15; ADR-19; PRD 8.1, FR-68–FR-74). The limit decides which counted
//! violation submits the attempt and may only be raised while the room is
//! Aktif; an amnesty resets the active count and reopens an attempt that a
//! focus violation had submitted, without adding time or erasing history.

use std::sync::atomic::{AtomicU64, Ordering};

use axum::http::{Method, StatusCode};
use boemi_domain::auth::Role;
use boemi_test_support::{
    TeacherFixture, TestApp, TestRequest, TestResponse, UserBuilder, assert_role_matrix,
    teacher_with_assignment,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

static NISN_SEQ: AtomicU64 = AtomicU64::new(15_000);

struct RoomFixture {
    teacher: TeacherFixture,
    id: String,
    code: String,
}

/// A Draf room with `n` questions; `limit` is sent only when given.
async fn draft_room(
    app: &TestApp,
    teacher: TeacherFixture,
    n: usize,
    limit: Option<u32>,
) -> RoomFixture {
    let mut body = json!({
        "title": "UH Batas Pelanggaran",
        "subject_id": teacher.subject_id,
        "target_class_ids": [teacher.class_id],
        "duration_minutes": 30,
    });
    if let Some(limit) = limit {
        body["max_focus_violations"] = json!(limit);
    }
    let res = app
        .send(
            TestRequest::post("/api/v1/teacher/rooms")
                .session(&teacher.cookie)
                .json(body),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let room = res.json.unwrap();
    let id = room["id"].as_str().unwrap().to_owned();
    let code = room["code"].as_str().unwrap().to_owned();
    for i in 0..n {
        let res = app
            .send(
                TestRequest::post(&format!("/api/v1/teacher/rooms/{id}/questions"))
                    .session(&teacher.cookie)
                    .json(json!({
                        "body": format!("Soal {}", i + 1),
                        "options": [
                            { "body": "A", "is_correct": true },
                            { "body": "B", "is_correct": false },
                            { "body": "C", "is_correct": false },
                        ]
                    })),
            )
            .await;
        assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    }
    RoomFixture { teacher, id, code }
}

async fn room_action(app: &TestApp, room: &RoomFixture, action: &str) -> TestResponse {
    app.send(
        TestRequest::post(&format!("/api/v1/teacher/rooms/{}/{action}", room.id))
            .session(&room.teacher.cookie),
    )
    .await
}

async fn active_room(app: &TestApp, username: &str, limit: Option<u32>) -> RoomFixture {
    let teacher = teacher_with_assignment(app, username).await;
    let room = draft_room(app, teacher, 2, limit).await;
    let res = room_action(app, &room, "activate").await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    room
}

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

async fn start_raw(app: &TestApp, cookie: &str, code: &str) -> TestResponse {
    app.send(TestRequest::post(&format!("/api/v1/student/rooms/{code}/attempt")).session(cookie))
        .await
}

/// Started attempt: `(attempt_id, session_id, body)`.
async fn start(app: &TestApp, cookie: &str, code: &str) -> (String, String, Value) {
    let res = start_raw(app, cookie, code).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.unwrap();
    (
        body["attempt_id"].as_str().unwrap().to_owned(),
        body["session_id"].as_str().unwrap().to_owned(),
        body,
    )
}

async fn violation(app: &TestApp, cookie: &str, attempt_id: &str, session: &str) -> TestResponse {
    app.send(
        TestRequest::post(&format!("/api/v1/student/attempts/{attempt_id}/violations"))
            .session(cookie)
            .header("x-attempt-session", session)
            .json(json!({ "kind": "tab_hidden", "duration_ms": 3200 })),
    )
    .await
}

async fn state(app: &TestApp, cookie: &str, attempt_id: &str, session: &str) -> TestResponse {
    app.send(
        TestRequest::get(&format!("/api/v1/student/attempts/{attempt_id}/state"))
            .session(cookie)
            .header("x-attempt-session", session),
    )
    .await
}

/// Saves the key ("A") of the first question, so the attempt scores 50.
async fn save_first_answer(
    app: &TestApp,
    cookie: &str,
    attempt_id: &str,
    session: &str,
    body: &Value,
) {
    let q = &body["questions"][0];
    let qid = q["id"].as_str().unwrap();
    // The per-student order may have moved the key.
    let oid = q["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["body"] == "A")
        .unwrap()["id"]
        .as_str()
        .unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(210)).await;
    let res = app
        .send(
            TestRequest::put(&format!(
                "/api/v1/student/attempts/{attempt_id}/answers/{qid}"
            ))
            .session(cookie)
            .header("x-attempt-session", session)
            .json(json!({ "option_id": oid, "client_seq": 1 })),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
}

async fn raise(app: &TestApp, cookie: &str, room_id: &str, limit: u32) -> TestResponse {
    app.send(
        TestRequest::put(&format!("/api/v1/teacher/rooms/{room_id}/focus-limit"))
            .session(cookie)
            .json(json!({ "max_focus_violations": limit })),
    )
    .await
}

async fn amnesty(app: &TestApp, cookie: &str, room_id: &str, attempt_id: &str) -> TestResponse {
    app.send(
        TestRequest::post(&format!(
            "/api/v1/teacher/rooms/{room_id}/attempts/{attempt_id}/amnesty"
        ))
        .session(cookie),
    )
    .await
}

async fn progress(app: &TestApp, cookie: &str, room_id: &str) -> Value {
    let res = app
        .send(
            TestRequest::get(&format!("/api/v1/teacher/rooms/{room_id}/progress")).session(cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    res.json.unwrap()
}

/// The only participant of a monitored room, after a leak check.
async fn monitor_item(app: &TestApp, cookie: &str, code: &str) -> Value {
    let res = app
        .send(TestRequest::get(&format!("/api/v1/monitor/snapshot?codes={code}")).session(cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let text = String::from_utf8_lossy(&res.bytes).into_owned();
    for forbidden in ["\"score\"", "correct_count", "nisn", "is_correct"] {
        assert!(!text.contains(forbidden), "bocor `{forbidden}`: {text}");
    }
    res.json.unwrap()["items"][0].clone()
}

#[derive(Debug, sqlx::FromRow)]
struct AttemptState {
    submitted: bool,
    submit_reason: Option<String>,
    score: Option<i32>,
    correct_count: Option<i32>,
    violation_count: i32,
    violations_forgiven: i32,
    amnesty_count: i32,
}

async fn attempt_state(pool: &PgPool, attempt_id: &str) -> AttemptState {
    sqlx::query_as(
        "SELECT submitted_at IS NOT NULL AS submitted, submit_reason::text AS submit_reason,
                score, correct_count, violation_count, violations_forgiven, amnesty_count
         FROM attempts WHERE id = $1",
    )
    .bind(attempt_id.parse::<Uuid>().unwrap())
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn audit_payloads(pool: &PgPool, action: &str) -> Vec<Value> {
    sqlx::query_scalar("SELECT payload FROM audit_logs WHERE action = $1 ORDER BY created_at")
        .bind(action)
        .fetch_all(pool)
        .await
        .unwrap()
}

async fn backdate_deadline(pool: &PgPool, attempt_id: &str) {
    sqlx::query("UPDATE attempts SET deadline_at = now() - interval '1 minute' WHERE id = $1")
        .bind(attempt_id.parse::<Uuid>().unwrap())
        .execute(pool)
        .await
        .unwrap();
}

fn progress_row<'a>(body: &'a Value, attempt_id: &str) -> &'a Value {
    body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["attempt_id"] == attempt_id)
        .unwrap()
}

fn assert_refused(res: &TestResponse, what: &str) {
    assert_eq!(res.status, StatusCode::CONFLICT, "{what}: {:?}", res.json);
    assert_eq!(res.code(), Some("AMNESTY_NOT_ALLOWED"), "{what}");
    assert_eq!(
        res.message(),
        Some(
            "Amnesti tidak bisa diberikan. Waktu siswa ini sudah habis atau ujiannya sudah dikirim."
        ),
        "{what}"
    );
}

// ---------- role matrix ----------

#[tokio::test]
async fn only_teachers_raise_the_limit_or_grant_amnesty() {
    let app = TestApp::spawn().await;
    assert_role_matrix(
        &app,
        app.router(),
        Method::PUT,
        &format!("/api/v1/teacher/rooms/{}/focus-limit", Uuid::now_v7()),
        Some(json!({ "max_focus_violations": 5 })),
        &[Role::Teacher],
    )
    .await;
    assert_role_matrix(
        &app,
        app.router(),
        Method::POST,
        &format!(
            "/api/v1/teacher/rooms/{}/attempts/{}/amnesty",
            Uuid::now_v7(),
            Uuid::now_v7()
        ),
        None,
        &[Role::Teacher],
    )
    .await;
}

// ---------- the limit as a room setting (FR-68) ----------

#[tokio::test]
async fn limit_defaults_to_two_and_is_validated_saved_and_duplicated() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let teacher = teacher_with_assignment(&app, "guru.batas").await;
    let cookie = teacher.cookie.clone();
    let subject_id = teacher.subject_id;

    // Not sent → 2, so rooms behave as before S15.
    let room = draft_room(&app, teacher, 1, None).await;
    let res = app
        .send(TestRequest::get(&format!("/api/v1/teacher/rooms/{}", room.id)).session(&cookie))
        .await;
    assert_eq!(res.json.unwrap()["max_focus_violations"], 2);

    for bad in [0, 1, 11] {
        let res = app
            .send(
                TestRequest::post("/api/v1/teacher/rooms")
                    .session(&cookie)
                    .json(json!({
                        "title": "Di luar batas",
                        "subject_id": subject_id,
                        "duration_minutes": 30,
                        "max_focus_violations": bad,
                    })),
            )
            .await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{bad}");
        assert_eq!(
            res.field_message("max_focus_violations"),
            Some("Isi antara 2 dan 10")
        );
    }

    // Draf: changed through PATCH, both up and down.
    for limit in [7, 3] {
        let res = app
            .send(
                TestRequest::patch(&format!("/api/v1/teacher/rooms/{}", room.id))
                    .session(&cookie)
                    .json(json!({ "max_focus_violations": limit })),
            )
            .await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
        assert_eq!(res.json.unwrap()["max_focus_violations"], limit);
    }
    let res = app
        .send(
            TestRequest::patch(&format!("/api/v1/teacher/rooms/{}", room.id))
                .session(&cookie)
                .json(json!({ "max_focus_violations": 11 })),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    // The raise endpoint is for Aktif rooms only.
    let res = raise(&app, &cookie, &room.id, 5).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("ROOM_LOCKED"));

    // A copy keeps the limit.
    let res = room_action(&app, &room, "duplicate").await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    assert_eq!(res.json.unwrap()["max_focus_violations"], 3);

    // The preview (the student info page as the teacher sees it) shows it.
    let res = app
        .send(
            TestRequest::get(&format!("/api/v1/teacher/rooms/{}/preview", room.id))
                .session(&cookie),
        )
        .await;
    assert_eq!(res.json.unwrap()["room"]["max_focus_violations"], 3);
}

#[tokio::test]
async fn limit_three_warns_twice_then_submits() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let room = active_room(&app, "guru.tiga", Some(3)).await;
    let cookie = student(&app, "siswa.tiga", room.teacher.class_id).await;

    let res = app
        .send(TestRequest::get(&format!("/api/v1/student/rooms/{}", room.code)).session(&cookie))
        .await;
    assert_eq!(res.json.unwrap()["max_focus_violations"], 3);

    let (id, session, body) = start(&app, &cookie, &room.code).await;
    assert_eq!(body["room"]["max_focus_violations"], 3);
    assert_eq!(body["active_violation_count"], 0);
    assert_eq!(body["amnesty_count"], 0);

    for n in 1..=2 {
        let res = violation(&app, &cookie, &id, &session).await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
        let v = res.json.unwrap();
        assert_eq!(v["outcome"], "warning", "pelanggaran ke-{n}");
        assert_eq!(v["violation_count"], n);
        assert_eq!(v["active_violation_count"], n);
        assert_eq!(v["max_focus_violations"], 3);
    }
    let res = violation(&app, &cookie, &id, &session).await;
    let v = res.json.unwrap();
    assert_eq!(v["outcome"], "submitted");
    assert_eq!(v["submit_reason"], "focus_violation");
    assert_eq!(v["active_violation_count"], 3);

    let row = attempt_state(app.pool(), &id).await;
    assert!(row.submitted);
    assert_eq!(row.submit_reason.as_deref(), Some("focus_violation"));
    assert_eq!(row.violation_count, 3);
}

// ---------- raising the limit while Aktif (FR-69) ----------

#[tokio::test]
async fn raising_applies_to_running_students_and_lowering_is_refused() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let room = active_room(&app, "guru.naik", None).await;
    let teacher = room.teacher.cookie.clone();
    let cookie = student(&app, "siswa.naik", room.teacher.class_id).await;
    let (id, session, _) = start(&app, &cookie, &room.code).await;

    // One violation at the default limit of 2: the next one would submit.
    let res = violation(&app, &cookie, &id, &session).await;
    assert_eq!(res.json.unwrap()["outcome"], "warning");

    let res = raise(&app, &teacher, &room.id, 4).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.json.unwrap()["max_focus_violations"], 4);

    // The student sees the new limit and the next violations only warn.
    let res = state(&app, &cookie, &id, &session).await;
    let s = res.json.unwrap();
    assert_eq!(s["max_focus_violations"], 4);
    assert_eq!(s["active_violation_count"], 1);
    for n in 2..=3 {
        let res = violation(&app, &cookie, &id, &session).await;
        let v = res.json.unwrap();
        assert_eq!(v["outcome"], "warning", "pelanggaran ke-{n}");
        assert_eq!(v["max_focus_violations"], 4);
    }

    // Never down, never outside 2–10; the same value is a no-op.
    let res = raise(&app, &teacher, &room.id, 3).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("max_focus_violations"),
        Some("Batas hanya bisa dinaikkan saat room aktif")
    );
    let res = raise(&app, &teacher, &room.id, 11).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("max_focus_violations"),
        Some("Isi antara 2 dan 10")
    );
    let res = raise(&app, &teacher, &room.id, 4).await;
    assert_eq!(res.status, StatusCode::OK);
    // PATCH stays closed once the room is Aktif.
    let res = app
        .send(
            TestRequest::patch(&format!("/api/v1/teacher/rooms/{}", room.id))
                .session(&teacher)
                .json(json!({ "max_focus_violations": 9 })),
        )
        .await;
    assert_eq!(res.code(), Some("ROOM_LOCKED"));

    let audited = audit_payloads(app.pool(), "room.focus_limit_changed").await;
    assert_eq!(audited.len(), 1, "no-op tidak diaudit");
    assert_eq!(audited[0], json!({ "from": 2, "to": 4 }));

    // Another teacher's room → 403; a closed room → 409.
    let other = teacher_with_assignment(&app, "guru.lain").await;
    let res = raise(&app, &other.cookie, &room.id, 6).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = room_action(&app, &room, "close").await;
    assert_eq!(res.status, StatusCode::OK);
    let res = raise(&app, &teacher, &room.id, 6).await;
    assert_eq!(res.code(), Some("ROOM_LOCKED"));
}

// ---------- amnesty: reset (FR-71) ----------

#[tokio::test]
async fn amnesty_resets_the_active_count_and_keeps_the_history() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let room = active_room(&app, "guru.reset", Some(3)).await;
    let teacher = room.teacher.cookie.clone();
    let cookie = student(&app, "siswa.reset", room.teacher.class_id).await;
    let (id, session, _) = start(&app, &cookie, &room.code).await;
    for _ in 0..2 {
        violation(&app, &cookie, &id, &session).await;
    }

    // The progress row offers the action and shows the count against the limit.
    let body = progress(&app, &teacher, &room.id).await;
    assert_eq!(body["max_focus_violations"], 3);
    let row = progress_row(&body, &id);
    assert_eq!(row["active_violation_count"], 2);
    assert_eq!(row["violation_count"], 2);
    assert_eq!(row["can_amnesty"], true);

    let res = amnesty(&app, &teacher, &room.id, &id).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let a = res.json.unwrap();
    assert_eq!(a["outcome"], "reset");
    assert_eq!(a["active_violation_count"], 0);
    assert_eq!(a["violation_count"], 2);
    assert_eq!(a["amnesty_count"], 1);

    // The student keeps the session and is told through `state`.
    let res = state(&app, &cookie, &id, &session).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let s = res.json.unwrap();
    assert_eq!(s["status"], "in_progress");
    assert_eq!(s["active_violation_count"], 0);
    assert_eq!(s["violation_count"], 2);
    assert_eq!(s["amnesty_count"], 1);

    // Nothing left to forgive: a second amnesty right away is refused.
    assert_refused(
        &amnesty(&app, &teacher, &room.id, &id).await,
        "amnesti kedua tanpa pelanggaran baru",
    );
    let body = progress(&app, &teacher, &room.id).await;
    assert_eq!(progress_row(&body, &id)["can_amnesty"], false);
    assert_eq!(progress_row(&body, &id)["amnesty_count"], 1);

    // The count starts over: it takes the full limit again to submit.
    for n in 1..=2 {
        let res = violation(&app, &cookie, &id, &session).await;
        let v = res.json.unwrap();
        assert_eq!(v["outcome"], "warning", "setelah amnesti ke-{n}");
        assert_eq!(v["active_violation_count"], n);
    }
    let res = violation(&app, &cookie, &id, &session).await;
    assert_eq!(res.json.unwrap()["outcome"], "submitted");

    let row = attempt_state(app.pool(), &id).await;
    assert_eq!(row.violation_count, 5, "total tidak pernah direset");
    assert_eq!(row.violations_forgiven, 2);
    assert_eq!(row.amnesty_count, 1);
    let recorded: i64 =
        sqlx::query_scalar("SELECT count(*) FROM focus_violations WHERE attempt_id = $1")
            .bind(id.parse::<Uuid>().unwrap())
            .fetch_one(app.pool())
            .await
            .unwrap();
    assert_eq!(recorded, 5, "baris pelanggaran tidak dihapus");

    let audited = audit_payloads(app.pool(), "attempt.amnesty").await;
    assert_eq!(audited.len(), 1);
    assert_eq!(audited[0]["outcome"], "reset");
    assert_eq!(audited[0]["forgiven"], 2);
    assert_eq!(audited[0]["amnesty_count"], 1);

    // Results show the total and the amnesty count.
    let res = app
        .send(
            TestRequest::get(&format!("/api/v1/teacher/rooms/{}/results", room.id))
                .session(&teacher),
        )
        .await;
    let results = res.json.unwrap();
    assert_eq!(results["max_focus_violations"], 3);
    let item = &results["items"][0];
    assert_eq!(item["violation_count"], 5);
    assert_eq!(item["active_violation_count"], 3);
    assert_eq!(item["amnesty_count"], 1);
}

// ---------- amnesty: reopen (FR-72) ----------

#[tokio::test]
async fn amnesty_reopens_an_attempt_submitted_by_a_focus_violation() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let room = active_room(&app, "guru.buka", None).await;
    let teacher = room.teacher.cookie.clone();
    let cookie = student(&app, "siswa.buka", room.teacher.class_id).await;
    let (id, session, body) = start(&app, &cookie, &room.code).await;
    let deadline = body["deadline_at"].as_str().unwrap().to_owned();
    save_first_answer(&app, &cookie, &id, &session, &body).await;

    violation(&app, &cookie, &id, &session).await;
    let res = violation(&app, &cookie, &id, &session).await;
    assert_eq!(res.json.unwrap()["outcome"], "submitted");
    let before = attempt_state(app.pool(), &id).await;
    assert!(before.submitted);
    assert_eq!(before.score, Some(50));
    // The student cannot get back in on their own.
    assert_eq!(
        start_raw(&app, &cookie, &room.code).await.code(),
        Some("ALREADY_SUBMITTED")
    );

    let body = progress(&app, &teacher, &room.id).await;
    assert_eq!(progress_row(&body, &id)["can_amnesty"], true);

    let res = amnesty(&app, &teacher, &room.id, &id).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let a = res.json.unwrap();
    assert_eq!(a["outcome"], "reopened");
    assert_eq!(a["deadline_at"], deadline.as_str(), "waktu tidak ditambah");
    assert!(a.get("score").is_none());

    let row = attempt_state(app.pool(), &id).await;
    assert!(!row.submitted);
    assert_eq!(row.submit_reason, None);
    assert_eq!(row.score, None);
    assert_eq!(row.correct_count, None);
    assert_eq!(row.violation_count, 2);
    assert_eq!(row.violations_forgiven, 2);

    // The page that was open before is locked out.
    let res = state(&app, &cookie, &id, &session).await;
    assert_eq!(res.code(), Some("SESSION_TAKEN_OVER"));

    // The student enters again with the saved answer and the same deadline.
    let res = start_raw(&app, &cookie, &room.code).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let text = String::from_utf8_lossy(&res.bytes).into_owned();
    for forbidden in ["is_correct", "\"score\"", "correct_count"] {
        assert!(!text.contains(forbidden), "bocor `{forbidden}`: {text}");
    }
    let again = res.json.unwrap();
    assert_eq!(again["attempt_id"], id.as_str());
    assert_ne!(again["session_id"], session.as_str());
    assert_eq!(again["deadline_at"], deadline.as_str());
    assert_eq!(again["answers"].as_array().unwrap().len(), 1);
    assert_eq!(again["active_violation_count"], 0);
    assert_eq!(again["amnesty_count"], 1);

    let audited = audit_payloads(app.pool(), "attempt.amnesty").await;
    assert_eq!(audited[0]["outcome"], "reopened");
    assert_eq!(audited[0]["previous_score"], 50);
    assert_eq!(audited[0]["previous_correct_count"], 1);
    assert!(audited[0]["previous_submitted_at"].is_string());

    // Closing the room finalizes it again and scores it afresh.
    let res = room_action(&app, &room, "close").await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json.unwrap()["attempts_finalized"], 1);
    let row = attempt_state(app.pool(), &id).await;
    assert!(row.submitted);
    assert_eq!(row.submit_reason.as_deref(), Some("room_closed"));
    assert_eq!(row.score, Some(50));
}

// ---------- amnesty: refusals ----------

#[tokio::test]
async fn amnesty_is_refused_when_it_would_undo_a_final_result() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let room = active_room(&app, "guru.tolak", None).await;
    let teacher = room.teacher.cookie.clone();
    let class_id = room.teacher.class_id;

    // Working with no violation: nothing to forgive.
    let clean = student(&app, "siswa.bersih", class_id).await;
    let (clean_id, _, _) = start(&app, &clean, &room.code).await;
    assert_refused(
        &amnesty(&app, &teacher, &room.id, &clean_id).await,
        "tanpa pelanggaran",
    );

    // Sent by the student: final, even with a warned violation.
    let manual = student(&app, "siswa.manual", class_id).await;
    let (manual_id, manual_session, _) = start(&app, &manual, &room.code).await;
    violation(&app, &manual, &manual_id, &manual_session).await;
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/student/attempts/{manual_id}/submit"))
                .session(&manual)
                .header("x-attempt-session", &manual_session),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_refused(
        &amnesty(&app, &teacher, &room.id, &manual_id).await,
        "dikirim siswa",
    );

    // Submitted by a violation, but the student's time is over.
    let late = student(&app, "siswa.telat", class_id).await;
    let (late_id, late_session, _) = start(&app, &late, &room.code).await;
    violation(&app, &late, &late_id, &late_session).await;
    violation(&app, &late, &late_id, &late_session).await;
    backdate_deadline(app.pool(), &late_id).await;
    assert_refused(
        &amnesty(&app, &teacher, &room.id, &late_id).await,
        "terkirim karena pelanggaran, waktu habis",
    );

    // Still working with a violation, but past the deadline.
    let slow = student(&app, "siswa.lambat", class_id).await;
    let (slow_id, slow_session, _) = start(&app, &slow, &room.code).await;
    violation(&app, &slow, &slow_id, &slow_session).await;
    backdate_deadline(app.pool(), &slow_id).await;
    assert_refused(
        &amnesty(&app, &teacher, &room.id, &slow_id).await,
        "sedang mengerjakan, waktu habis",
    );

    // The progress rows agree with the endpoint.
    let body = progress(&app, &teacher, &room.id).await;
    for id in [&clean_id, &manual_id, &late_id, &slow_id] {
        assert_eq!(progress_row(&body, id)["can_amnesty"], false, "{id}");
    }

    // Ownership and addressing.
    let other = teacher_with_assignment(&app, "guru.asing").await;
    let res = amnesty(&app, &other.cookie, &room.id, &clean_id).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let other_room = draft_room(&app, other, 1, None).await;
    let res = amnesty(&app, &other_room.teacher.cookie, &other_room.id, &clean_id).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "attempt dari room lain");
    let res = amnesty(&app, &teacher, &Uuid::now_v7().to_string(), &clean_id).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    // A closed room: nothing can be reopened.
    let warned = student(&app, "siswa.tegur", class_id).await;
    let (warned_id, warned_session, _) = start(&app, &warned, &room.code).await;
    violation(&app, &warned, &warned_id, &warned_session).await;
    let res = room_action(&app, &room, "close").await;
    assert_eq!(res.status, StatusCode::OK);
    assert_refused(
        &amnesty(&app, &teacher, &room.id, &warned_id).await,
        "room ditutup",
    );
    assert_eq!(audit_payloads(app.pool(), "attempt.amnesty").await.len(), 0);
}

// ---------- monitoring (FR-74) ----------

#[tokio::test]
async fn monitor_shows_the_count_against_the_limit_and_the_last_chance() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let room = active_room(&app, "guru.pantau", Some(3)).await;
    let teacher = room.teacher.cookie.clone();
    let cookie = student(&app, "siswa.pantau", room.teacher.class_id).await;
    let (id, session, _) = start(&app, &cookie, &room.code).await;

    violation(&app, &cookie, &id, &session).await;
    let item = monitor_item(&app, &teacher, &room.code).await;
    assert_eq!(item["active_violation_count"], 1);
    assert_eq!(item["max_focus_violations"], 3);
    assert_eq!(item["needs_attention"], true);
    assert_eq!(item["last_chance"], false);

    violation(&app, &cookie, &id, &session).await;
    let item = monitor_item(&app, &teacher, &room.code).await;
    assert_eq!(item["active_violation_count"], 2);
    assert_eq!(item["needs_attention"], true);
    assert_eq!(item["last_chance"], true);

    let res = amnesty(&app, &teacher, &room.id, &id).await;
    assert_eq!(res.status, StatusCode::OK);
    let item = monitor_item(&app, &teacher, &room.code).await;
    assert_eq!(item["violation_count"], 2, "total tetap");
    assert_eq!(item["active_violation_count"], 0);
    assert_eq!(item["amnesty_count"], 1);
    assert_eq!(item["needs_attention"], false);
    assert_eq!(item["last_chance"], false);

    // Raising the limit moves a student out of "last chance".
    violation(&app, &cookie, &id, &session).await;
    violation(&app, &cookie, &id, &session).await;
    let item = monitor_item(&app, &teacher, &room.code).await;
    assert_eq!(item["last_chance"], true);
    let res = raise(&app, &teacher, &room.id, 5).await;
    assert_eq!(res.status, StatusCode::OK);
    let item = monitor_item(&app, &teacher, &room.code).await;
    assert_eq!(item["max_focus_violations"], 5);
    assert_eq!(item["last_chance"], false);
    assert_eq!(item["needs_attention"], true);
}

// ---------- concurrency (`docs/TRD.md` 6.13: lock order room → attempt) ----------

#[tokio::test]
async fn amnesty_racing_a_close_never_leaves_an_open_attempt_in_a_closed_room() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    for round in 0..4 {
        let room = active_room(&app, &format!("guru.balap{round}"), None).await;
        let teacher = room.teacher.cookie.clone();
        let cookie = student(&app, &format!("siswa.balap{round}"), room.teacher.class_id).await;
        let (id, session, _) = start(&app, &cookie, &room.code).await;
        violation(&app, &cookie, &id, &session).await;
        violation(&app, &cookie, &id, &session).await;

        let (amnesty_res, close_res) = tokio::join!(
            amnesty(&app, &teacher, &room.id, &id),
            room_action(&app, &room, "close"),
        );
        assert_eq!(close_res.status, StatusCode::OK, "{:?}", close_res.json);
        let row = attempt_state(app.pool(), &id).await;
        assert!(
            row.submitted,
            "ronde {round}: attempt terbuka di room tertutup"
        );
        assert!(row.score.is_some());
        let reopened = match amnesty_res.status {
            // The amnesty won: the close finalized the reopened attempt.
            StatusCode::OK => {
                assert_eq!(row.submit_reason.as_deref(), Some("room_closed"));
                true
            }
            // The close won: the amnesty was refused and nothing changed.
            StatusCode::CONFLICT => {
                assert_eq!(amnesty_res.code(), Some("AMNESTY_NOT_ALLOWED"));
                assert_eq!(row.submit_reason.as_deref(), Some("focus_violation"));
                assert_eq!(row.amnesty_count, 0);
                false
            }
            other => panic!("status tak terduga {other}: {:?}", amnesty_res.json),
        };
        let scored: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit_logs WHERE action = 'attempt.submitted' AND entity_id = $1",
        )
        .bind(&id)
        .fetch_one(app.pool())
        .await
        .unwrap();
        // Once by the violation, plus once more only when it was reopened.
        assert_eq!(scored, if reopened { 2 } else { 1 }, "ronde {round}");
    }
}

#[tokio::test]
async fn amnesty_racing_a_new_violation_keeps_the_counters_consistent() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let room = active_room(&app, "guru.serempak", Some(4)).await;
    let teacher = room.teacher.cookie.clone();
    let cookie = student(&app, "siswa.serempak", room.teacher.class_id).await;
    let (id, session, _) = start(&app, &cookie, &room.code).await;
    violation(&app, &cookie, &id, &session).await;
    violation(&app, &cookie, &id, &session).await;

    let (amnesty_res, violation_res) = tokio::join!(
        amnesty(&app, &teacher, &room.id, &id),
        violation(&app, &cookie, &id, &session),
    );
    assert_eq!(amnesty_res.status, StatusCode::OK, "{:?}", amnesty_res.json);
    assert_eq!(
        violation_res.status,
        StatusCode::OK,
        "{:?}",
        violation_res.json
    );
    assert_eq!(violation_res.json.unwrap()["outcome"], "warning");
    let row = attempt_state(app.pool(), &id).await;
    assert!(!row.submitted);
    assert_eq!(row.violation_count, 3);
    assert_eq!(row.amnesty_count, 1);
    // Either order is fine: the forgiven part never exceeds the total, and
    // the active count is whatever came after the amnesty.
    let active = row.violation_count - row.violations_forgiven;
    assert!(active == 0 || active == 1, "aktif {active}");
}
