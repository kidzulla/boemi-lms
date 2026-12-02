//! S6: exam resilience (`docs/TRD.md` 5, 6.2 step 4–5, 6.4, 14 S6; ADR-05;
//! PRD 8.1–8.3): one active session per attempt (`SESSION_TAKEN_OVER`), focus
//! violations counted on the locked row (first warns, second submits with
//! `focus_violation`), `page_closed` counted on resume, and four concurrent
//! submit triggers scoring exactly once.

use std::sync::atomic::{AtomicU64, Ordering};

use axum::http::{Method, StatusCode};
use boemi_api::services::attempts::sweep_due;
use boemi_domain::auth::Role;
use boemi_test_support::{
    TeacherFixture, TestApp, TestRequest, TestResponse, UserBuilder, assert_role_matrix,
    teacher_with_assignment,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

static NISN_SEQ: AtomicU64 = AtomicU64::new(5000);

struct RoomFixture {
    teacher: TeacherFixture,
    id: String,
    code: String,
}

async fn active_room(app: &TestApp, n: usize) -> RoomFixture {
    let teacher = teacher_with_assignment(app, "guru.s6").await;
    let res = app
        .send(
            TestRequest::post("/api/v1/teacher/rooms")
                .session(&teacher.cookie)
                .json(json!({
                    "title": "UH Ketahanan",
                    "subject_id": teacher.subject_id,
                    "target_class_ids": [teacher.class_id],
                    "duration_minutes": 30,
                })),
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
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/teacher/rooms/{id}/activate"))
                .session(&teacher.cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    RoomFixture { teacher, id, code }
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

/// Started attempt: `(attempt_id, session_id, body)`.
async fn start(app: &TestApp, cookie: &str, code: &str) -> (String, String, Value) {
    let res = app
        .send(TestRequest::post(&format!("/api/v1/student/rooms/{code}/attempt")).session(cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.unwrap();
    (
        body["attempt_id"].as_str().unwrap().to_owned(),
        body["session_id"].as_str().unwrap().to_owned(),
        body,
    )
}

async fn start_raw(app: &TestApp, cookie: &str, code: &str) -> TestResponse {
    app.send(TestRequest::post(&format!("/api/v1/student/rooms/{code}/attempt")).session(cookie))
        .await
}

fn with_session(req: TestRequest, session: Option<&str>) -> TestRequest {
    match session {
        Some(s) => req.header("x-attempt-session", s),
        None => req,
    }
}

async fn violation(
    app: &TestApp,
    cookie: &str,
    attempt_id: &str,
    session: Option<&str>,
    kind: &str,
) -> TestResponse {
    app.send(with_session(
        TestRequest::post(&format!("/api/v1/student/attempts/{attempt_id}/violations"))
            .session(cookie)
            .json(
                json!({ "kind": kind, "occurred_at": "2026-11-17T08:00:00Z", "duration_ms": 3200 }),
            ),
        session,
    ))
    .await
}

async fn save(
    app: &TestApp,
    cookie: &str,
    attempt_id: &str,
    session: Option<&str>,
    qid: &str,
    oid: &str,
    seq: i64,
) -> TestResponse {
    tokio::time::sleep(std::time::Duration::from_millis(210)).await;
    app.send(with_session(
        TestRequest::put(&format!(
            "/api/v1/student/attempts/{attempt_id}/answers/{qid}"
        ))
        .session(cookie)
        .json(json!({ "option_id": oid, "client_seq": seq })),
        session,
    ))
    .await
}

async fn submit(
    app: &TestApp,
    cookie: &str,
    attempt_id: &str,
    session: Option<&str>,
) -> TestResponse {
    app.send(with_session(
        TestRequest::post(&format!("/api/v1/student/attempts/{attempt_id}/submit")).session(cookie),
        session,
    ))
    .await
}

async fn state(
    app: &TestApp,
    cookie: &str,
    attempt_id: &str,
    session: Option<&str>,
) -> TestResponse {
    app.send(with_session(
        TestRequest::get(&format!("/api/v1/student/attempts/{attempt_id}/state")).session(cookie),
        session,
    ))
    .await
}

fn first_choice(body: &Value) -> (String, String) {
    let q = &body["questions"][0];
    (
        q["id"].as_str().unwrap().to_owned(),
        q["options"][0]["id"].as_str().unwrap().to_owned(),
    )
}

async fn attempt_row(pool: &PgPool, attempt_id: &str) -> (Option<String>, Option<i32>, i32) {
    sqlx::query_as::<_, (Option<String>, Option<i32>, i32)>(
        "SELECT submit_reason::text, score, violation_count FROM attempts WHERE id = $1",
    )
    .bind(attempt_id.parse::<Uuid>().unwrap())
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn violation_rows(pool: &PgPool, attempt_id: &str) -> Vec<String> {
    sqlx::query_scalar::<_, String>(
        "SELECT kind::text FROM focus_violations WHERE attempt_id = $1 ORDER BY occurred_at, id",
    )
    .bind(attempt_id.parse::<Uuid>().unwrap())
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn audit_count(pool: &PgPool, action: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE action = $1")
        .bind(action)
        .fetch_one(pool)
        .await
        .unwrap()
}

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
async fn only_students_report_violations() {
    let app = TestApp::spawn().await;
    assert_role_matrix(
        &app,
        app.router(),
        Method::POST,
        &format!("/api/v1/student/attempts/{}/violations", Uuid::now_v7()),
        Some(json!({ "kind": "tab_hidden" })),
        &[Role::Student],
    )
    .await;
}

// ---------- one active session (TRD 5, 6.2 step 5, PRD 8.3) ----------

#[tokio::test]
async fn a_second_start_takes_over_and_locks_the_old_session() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let room = active_room(&app, 2).await;
    let cookie = student(&app, "siswa.duatab", room.teacher.class_id).await;
    let (id, session_a, body) = start(&app, &cookie, &room.code).await;
    let (qid, oid) = first_choice(&body);

    // Tab A works.
    let res = save(&app, &cookie, &id, Some(&session_a), &qid, &oid, 1).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);

    // Tab B (another device) resumes: new session, A is now stale.
    let (id_b, session_b, body_b) = start(&app, &cookie, &room.code).await;
    assert_eq!(id_b, id);
    assert_ne!(session_a, session_b);
    assert_eq!(body_b["answers"].as_array().unwrap().len(), 1);
    assert_eq!(body_b["violation_count"], 0);
    assert_eq!(body_b["focus_blur_threshold_ms"], 2000);

    for (what, res) in [
        (
            "answers",
            save(&app, &cookie, &id, Some(&session_a), &qid, &oid, 2).await,
        ),
        ("state", state(&app, &cookie, &id, Some(&session_a)).await),
        (
            "violations",
            violation(&app, &cookie, &id, Some(&session_a), "tab_hidden").await,
        ),
        ("submit", submit(&app, &cookie, &id, Some(&session_a)).await),
        ("tanpa header", state(&app, &cookie, &id, None).await),
        (
            "header acak",
            state(&app, &cookie, &id, Some(&Uuid::now_v7().to_string())).await,
        ),
    ] {
        assert_eq!(res.status, StatusCode::CONFLICT, "{what}: {:?}", res.json);
        assert_eq!(res.code(), Some("SESSION_TAKEN_OVER"), "{what}");
        assert_eq!(res.message(), Some("Ujian dibuka di tempat lain"), "{what}");
    }
    // Nothing from the stale tab was applied or counted.
    let (reason, _, count) = attempt_row(app.pool(), &id).await;
    assert!(
        reason.is_none(),
        "submit dari sesi lama tidak boleh berlaku"
    );
    assert_eq!(count, 0);

    // Tab B keeps working and sees the answer A saved before the takeover.
    let res = state(&app, &cookie, &id, Some(&session_b)).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let st = res.json.unwrap();
    assert_eq!(st["status"], "in_progress");
    assert_eq!(st["answered_count"], 1);
    assert_eq!(st["violation_count"], 0);
    let res = save(&app, &cookie, &id, Some(&session_b), &qid, &oid, 3).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(audit_count(app.pool(), "attempt.resumed").await, 1);
}

// ---------- focus mode (TRD 6.4, PRD 8.1) ----------

#[tokio::test]
async fn first_violation_warns_second_submits_with_focus_violation() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let room = active_room(&app, 3).await;
    let cookie = student(&app, "siswa.fokus", room.teacher.class_id).await;
    let (id, session, body) = start(&app, &cookie, &room.code).await;
    let (qid, oid) = first_choice(&body);
    let res = save(&app, &cookie, &id, Some(&session), &qid, &oid, 1).await;
    assert_eq!(res.status, StatusCode::OK);

    // Unknown kind → 422.
    let res = violation(&app, &cookie, &id, Some(&session), "alt_tab").await;
    assert_eq!(
        res.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{:?}",
        res.json
    );

    // 1st: warning, timer keeps running.
    let res = violation(&app, &cookie, &id, Some(&session), "tab_hidden").await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_no_leak(&res, "POST violations");
    let v = res.json.unwrap();
    assert_eq!(v["outcome"], "warning");
    assert_eq!(v["violation_count"], 1);
    assert_eq!(v["kind"], "tab_hidden");
    assert!(v["submit_reason"].is_null());
    assert!(v["server_now"].is_string());
    assert_eq!(violation_rows(app.pool(), &id).await, ["tab_hidden"]);
    let res = state(&app, &cookie, &id, Some(&session)).await;
    assert_eq!(res.status, StatusCode::OK);
    let st = res.json.unwrap();
    assert_eq!(st["status"], "in_progress");
    assert_eq!(st["violation_count"], 1);
    // Resume shows the count so the client can warn on return.
    let (_, session, body) = start(&app, &cookie, &room.code).await;
    assert_eq!(body["violation_count"], 1);

    // 2nd: submitted with focus_violation in the same transaction.
    let res = violation(&app, &cookie, &id, Some(&session), "window_blur").await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_no_leak(&res, "POST violations ke-2");
    let v = res.json.unwrap();
    assert_eq!(v["outcome"], "submitted");
    assert_eq!(v["violation_count"], 2);
    assert_eq!(v["submit_reason"], "focus_violation");
    let (reason, score, count) = attempt_row(app.pool(), &id).await;
    assert_eq!(reason.as_deref(), Some("focus_violation"));
    assert_eq!(score, Some(33), "1 benar dari 3");
    assert_eq!(count, 2);
    assert_eq!(
        violation_rows(app.pool(), &id).await,
        ["tab_hidden", "window_blur"]
    );
    assert_eq!(audit_count(app.pool(), "attempt.violation").await, 2);
    assert_eq!(audit_count(app.pool(), "attempt.submitted").await, 1);

    // Everything after that is ATTEMPT_SUBMITTED with the reason.
    for res in [
        violation(&app, &cookie, &id, Some(&session), "tab_hidden").await,
        save(&app, &cookie, &id, Some(&session), &qid, &oid, 2).await,
        submit(&app, &cookie, &id, Some(&session)).await,
    ] {
        assert_eq!(res.status, StatusCode::CONFLICT, "{:?}", res.json);
        assert_eq!(res.code(), Some("ATTEMPT_SUBMITTED"));
        assert_eq!(
            res.json.as_ref().unwrap()["submit_reason"],
            "focus_violation"
        );
    }
    let res = state(&app, &cookie, &id, Some(&session)).await;
    assert_eq!(res.json.unwrap()["submit_reason"], "focus_violation");
    let res = start_raw(&app, &cookie, &room.code).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("ALREADY_SUBMITTED"));
    assert_eq!(audit_count(app.pool(), "attempt.submitted").await, 1);
}

#[tokio::test]
async fn violation_after_the_deadline_ends_with_time_up() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let room = active_room(&app, 1).await;
    let cookie = student(&app, "siswa.telat6", room.teacher.class_id).await;
    let (id, session, _) = start(&app, &cookie, &room.code).await;
    backdate_deadline(app.pool(), &id, 10).await;
    let res = violation(&app, &cookie, &id, Some(&session), "tab_hidden").await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{:?}", res.json);
    assert_eq!(res.code(), Some("ATTEMPT_SUBMITTED"));
    assert_eq!(res.json.unwrap()["submit_reason"], "time_up");
    let (reason, _, count) = attempt_row(app.pool(), &id).await;
    assert_eq!(reason.as_deref(), Some("time_up"));
    assert_eq!(count, 0, "tidak dihitung setelah waktu habis");
}

// ---------- page_closed recorded only (PM decision S6, PRD 8.2) ----------

#[tokio::test]
async fn page_closed_is_recorded_but_never_counted() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let room = active_room(&app, 2).await;
    let cookie = student(&app, "siswa.tutuptab", room.teacher.class_id).await;
    let (id, session, _) = start(&app, &cookie, &room.code).await;

    // Beacon (twice: pagehide can fire more than once) → recorded, count unchanged.
    for _ in 0..2 {
        let res = violation(&app, &cookie, &id, Some(&session), "page_closed").await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
        assert_no_leak(&res, "POST violations page_closed");
        let v = res.json.unwrap();
        assert_eq!(v["outcome"], "recorded");
        assert_eq!(v["violation_count"], 0);
        assert!(v["submit_reason"].is_null());
    }
    assert_eq!(
        violation_rows(app.pool(), &id).await,
        ["page_closed", "page_closed"]
    );
    assert_eq!(audit_count(app.pool(), "attempt.page_closed").await, 2);
    assert_eq!(audit_count(app.pool(), "attempt.violation").await, 0);

    // Resume (reload or reopening the tab) → still running, nothing counted.
    let (_, session, body) = start(&app, &cookie, &room.code).await;
    assert_eq!(body["violation_count"], 0);
    let (reason, _, count) = attempt_row(app.pool(), &id).await;
    assert!(reason.is_none());
    assert_eq!(count, 0);

    // Real violations still count from zero: 1st warns, 2nd submits.
    let res = violation(&app, &cookie, &id, Some(&session), "tab_hidden").await;
    assert_eq!(res.json.unwrap()["outcome"], "warning");
    let res = violation(&app, &cookie, &id, Some(&session), "page_closed").await;
    assert_eq!(
        res.json.unwrap()["violation_count"],
        1,
        "page_closed tidak menambah"
    );
    let res = violation(&app, &cookie, &id, Some(&session), "window_blur").await;
    assert_eq!(res.json.unwrap()["outcome"], "submitted");
    let (reason, _, count) = attempt_row(app.pool(), &id).await;
    assert_eq!(reason.as_deref(), Some("focus_violation"));
    assert_eq!(count, 2);
    assert_eq!(
        violation_rows(app.pool(), &id).await,
        [
            "page_closed",
            "page_closed",
            "tab_hidden",
            "page_closed",
            "window_blur"
        ]
    );
}

// ---------- AC S6: four concurrent submit triggers → exactly one score ----------

#[tokio::test]
async fn four_concurrent_submit_triggers_score_exactly_once() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let room = active_room(&app, 2).await;
    let cookie = student(&app, "siswa.balapan", room.teacher.class_id).await;
    let (id, session, body) = start(&app, &cookie, &room.code).await;
    let (qid, oid) = first_choice(&body);
    let res = save(&app, &cookie, &id, Some(&session), &qid, &oid, 1).await;
    assert_eq!(res.status, StatusCode::OK);
    // First violation already counted, so the next one is the 2nd.
    let res = violation(&app, &cookie, &id, Some(&session), "tab_hidden").await;
    assert_eq!(res.json.unwrap()["outcome"], "warning");
    // Deadline passed (beyond the grace) so the sweeper picks it up too.
    backdate_deadline(app.pool(), &id, 10).await;

    let manual = submit(&app, &cookie, &id, Some(&session));
    let second = violation(&app, &cookie, &id, Some(&session), "window_blur");
    let close = app.send(
        TestRequest::post(&format!("/api/v1/teacher/rooms/{}/close", room.id))
            .session(&room.teacher.cookie),
    );
    let sweep = sweep_due(
        app.pool(),
        OffsetDateTime::now_utc(),
        app.config().autosave_grace_seconds,
    );
    let (manual, second, close, sweep) = tokio::join!(manual, second, close, sweep);

    assert_eq!(close.status, StatusCode::OK, "{:?}", close.json);
    let sweep = sweep.expect("sweep gagal");
    assert!(
        manual.status == StatusCode::OK || manual.code() == Some("ATTEMPT_SUBMITTED"),
        "{:?}",
        manual.json
    );
    assert!(
        second.status == StatusCode::OK || second.code() == Some("ATTEMPT_SUBMITTED"),
        "{:?}",
        second.json
    );
    let winners = u64::from(manual.status == StatusCode::OK)
        + u64::from(
            second
                .json
                .as_ref()
                .is_some_and(|v| v["outcome"] == "submitted"),
        )
        + close.json.as_ref().unwrap()["attempts_finalized"]
            .as_u64()
            .unwrap()
        + sweep.finalized;
    // The deadline is already past, so a request that arrives first may
    // finalize inline with `time_up` and still answer ATTEMPT_SUBMITTED (not
    // counted above). The guarantee is "scored exactly once": at most one
    // trigger reports the win, and exactly one `attempt.submitted` exists.
    assert!(
        winners <= 1,
        "lebih dari satu pemicu memfinalisasi: {winners}"
    );
    assert_eq!(
        audit_count(app.pool(), "attempt.submitted").await,
        1,
        "attempt harus dinilai tepat sekali"
    );
    let (reason, score, _) = attempt_row(app.pool(), &id).await;
    assert!(reason.is_some());
    assert_eq!(score, Some(50), "1 benar dari 2, dinilai sekali");
}
