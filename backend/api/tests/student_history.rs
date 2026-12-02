//! S7: `GET /student/history`, `GET /student/history/{room_id}` (FR-31,
//! FR-36–FR-38) and closing a room while students work (FR-26, FR-30, PRD
//! 8.3): three statuses, the filter, ownership, ADR-06, no score before the
//! room is `closed`, and `ATTEMPT_SUBMITTED room_closed` afterwards.

use std::sync::atomic::{AtomicU64, Ordering};

use axum::http::{Method, StatusCode};
use boemi_domain::auth::Role;
use boemi_test_support::{
    TeacherFixture, TestApp, TestRequest, TestResponse, UserBuilder, assert_role_matrix,
    seed_class, teacher_with_assignment,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

static NISN_SEQ: AtomicU64 = AtomicU64::new(500_000);

struct RoomFixture {
    id: String,
    code: String,
}

/// An active room of `teacher` with two three-option questions
/// (keys: option 0 and option 1), targeting the teacher's class.
async fn active_room(app: &TestApp, teacher: &TeacherFixture, title: &str) -> RoomFixture {
    let res = app
        .send(
            TestRequest::post("/api/v1/teacher/rooms")
                .session(&teacher.cookie)
                .json(json!({
                    "title": title,
                    "subject_id": teacher.subject_id,
                    "target_class_ids": [teacher.class_id],
                    "duration_minutes": 30,
                    "shuffle_questions": false,
                    "shuffle_options": false,
                })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let room = res.json.unwrap();
    let id = room["id"].as_str().unwrap().to_owned();
    let code = room["code"].as_str().unwrap().to_owned();
    for i in 0..2usize {
        let res = app
            .send(
                TestRequest::post(&format!("/api/v1/teacher/rooms/{id}/questions"))
                    .session(&teacher.cookie)
                    .json(json!({
                        "body": format!("Soal {}", i + 1),
                        "options": [
                            { "body": "A", "is_correct": i == 0 },
                            { "body": "B", "is_correct": i == 1 },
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
    RoomFixture { id, code }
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

/// Starts the attempt and returns `(attempt_id, session_id, first question
/// id, its correct option id)`.
async fn start(app: &TestApp, cookie: &str, code: &str) -> (String, String, String, String) {
    let res = app
        .send(TestRequest::post(&format!("/api/v1/student/rooms/{code}/attempt")).session(cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.unwrap();
    let q = &body["questions"][0];
    let correct = q["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["body"] == "A")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    (
        body["attempt_id"].as_str().unwrap().to_owned(),
        body["session_id"].as_str().unwrap().to_owned(),
        q["id"].as_str().unwrap().to_owned(),
        correct,
    )
}

async fn save(
    app: &TestApp,
    cookie: &str,
    attempt_id: &str,
    session: &str,
    qid: &str,
    option_id: &str,
    seq: i64,
) -> TestResponse {
    app.send(
        TestRequest::put(&format!(
            "/api/v1/student/attempts/{attempt_id}/answers/{qid}"
        ))
        .session(cookie)
        .header("x-attempt-session", session)
        .json(json!({ "option_id": option_id, "client_seq": seq })),
    )
    .await
}

async fn submit(app: &TestApp, cookie: &str, attempt_id: &str, session: &str) -> TestResponse {
    app.send(
        TestRequest::post(&format!("/api/v1/student/attempts/{attempt_id}/submit"))
            .session(cookie)
            .header("x-attempt-session", session),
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

async fn history(app: &TestApp, cookie: &str, status: Option<&str>) -> TestResponse {
    let path = match status {
        Some(s) => format!("/api/v1/student/history?status={s}"),
        None => "/api/v1/student/history".to_owned(),
    };
    app.send(TestRequest::get(&path).session(cookie)).await
}

async fn detail(app: &TestApp, cookie: &str, room_id: &str) -> TestResponse {
    app.send(TestRequest::get(&format!("/api/v1/student/history/{room_id}")).session(cookie))
        .await
}

async fn close(app: &TestApp, teacher: &TeacherFixture, room_id: &str) -> Value {
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/teacher/rooms/{room_id}/close"))
                .session(&teacher.cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    res.json.unwrap()
}

fn items(res: &TestResponse) -> Vec<Value> {
    res.json.as_ref().unwrap()["items"]
        .as_array()
        .unwrap()
        .clone()
}

fn item_for<'a>(items: &'a [Value], room_id: &str) -> &'a Value {
    items
        .iter()
        .find(|i| i["room_id"] == room_id)
        .unwrap_or_else(|| panic!("room {room_id} tidak ada di riwayat: {items:?}"))
}

/// The never-leak rule (`docs/TRD.md` 7): no key, no score, before closed.
fn assert_no_leak(res: &TestResponse, what: &str) {
    let text = String::from_utf8_lossy(&res.bytes);
    for forbidden in ["is_correct", "\"score\"", "correct_count"] {
        assert!(
            !text.contains(forbidden),
            "{what} membocorkan `{forbidden}`: {text}"
        );
    }
}

async fn db_score(pool: &PgPool, attempt_id: &str) -> (Option<i32>, Option<i32>, Option<String>) {
    let id: Uuid = attempt_id.parse().unwrap();
    sqlx::query_as("SELECT score, correct_count, submit_reason::text FROM attempts WHERE id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

// ---------- role matrix ----------

#[tokio::test]
async fn only_students_reach_history() {
    let app = TestApp::spawn().await;
    let router = app.router();
    assert_role_matrix(
        &app,
        router.clone(),
        Method::GET,
        "/api/v1/student/history",
        None,
        &[Role::Student],
    )
    .await;
    // A random room id: the student gets 404 (not 401/403).
    assert_role_matrix(
        &app,
        router,
        Method::GET,
        &format!("/api/v1/student/history/{}", Uuid::now_v7()),
        None,
        &[Role::Student],
    )
    .await;
}

// ---------- history ----------

#[tokio::test]
async fn history_has_three_statuses_a_filter_and_no_score_before_closed() {
    let app = TestApp::spawn().await;
    let teacher = teacher_with_assignment(&app, "guru.riwayat").await;
    let other_class = seed_class(&app, "9Z", "2026/2027").await;
    let room1 = active_room(&app, &teacher, "UH 1").await;
    let room2 = active_room(&app, &teacher, "UH 2").await;

    // s1 (target class): finished room1 with 1/2 correct, room2 still running.
    let s1 = student(&app, "siswa.r1", teacher.class_id).await;
    let (a1, sess1, q1, correct1) = start(&app, &s1, &room1.code).await;
    assert_eq!(
        save(&app, &s1, &a1, &sess1, &q1, &correct1, 1).await.status,
        StatusCode::OK
    );
    assert_eq!(submit(&app, &s1, &a1, &sess1).await.status, StatusCode::OK);
    let (a2, _, _, _) = start(&app, &s1, &room2.code).await;
    // s2 (target class): never started anything.
    let s2 = student(&app, "siswa.r2", teacher.class_id).await;
    // s3 (another class, ADR-06): took room1 anyway, answered nothing.
    let s3 = student(&app, "siswa.r3", other_class).await;
    let (a3, sess3, _, _) = start(&app, &s3, &room1.code).await;
    assert_eq!(submit(&app, &s3, &a3, &sess3).await.status, StatusCode::OK);

    // Before the rooms are closed: waiting only, nothing leaks, newest first.
    let res = history(&app, &s1, None).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_no_leak(&res, "riwayat sebelum ditutup");
    let list = items(&res);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["room_id"], room2.id, "attempt terbaru di atas");
    let r1 = item_for(&list, &room1.id);
    assert_eq!(r1["result"]["status"], "waiting_result");
    assert_eq!(r1["result"]["in_progress"], false);
    assert!(r1["result"]["submitted_at"].is_string());
    assert_eq!(r1["title"], "UH 1");
    assert_eq!(r1["subject"]["id"], teacher.subject_id.to_string());
    assert!(r1["teacher_name"].is_string());
    assert!(r1["closed_at"].is_null());
    let r2 = item_for(&list, &room2.id);
    assert_eq!(r2["result"]["status"], "waiting_result");
    assert_eq!(r2["result"]["in_progress"], true);
    assert_eq!(r2["code"], room2.code);
    assert!(r2["result"]["submitted_at"].is_null());

    let res = detail(&app, &s1, &room1.id).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_no_leak(&res, "detail sebelum ditutup");
    let d = res.json.unwrap();
    assert_eq!(d["result"]["status"], "waiting_result");
    assert_eq!(d["question_count"], 2);
    assert_eq!(d["duration_minutes"], 30);

    // s2 has no attempt and no closed room yet: empty, and detail is 404.
    let res = history(&app, &s2, None).await;
    assert_eq!(res.status, StatusCode::OK);
    assert!(
        items(&res).is_empty(),
        "room Aktif tanpa attempt tidak tampil"
    );
    let res = detail(&app, &s2, &room1.id).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.code(), Some("NOT_FOUND"));

    // Close room1: scores are released at once, for everyone (FR-30).
    let closed = close(&app, &teacher, &room1.id).await;
    assert_eq!(closed["attempts_finalized"], 0);
    assert_eq!(closed["attempts_pending"], 0);

    let res = history(&app, &s1, None).await;
    let list = items(&res);
    assert_eq!(list.len(), 2);
    assert_eq!(
        list[0]["room_id"], room2.id,
        "urutan tetap berdasarkan waktu"
    );
    let r1 = item_for(&list, &room1.id);
    assert_eq!(r1["result"]["status"], "score_available");
    assert_eq!(r1["result"]["score"], 50, "1 benar dari 2 soal");
    assert_eq!(r1["result"]["correct_count"], 1);
    assert_eq!(r1["result"]["total_questions"], 2);
    assert_eq!(r1["result"]["submit_reason"], "manual");
    assert!(r1["result"]["started_at"].is_string());
    assert!(r1["result"]["submitted_at"].is_string());
    assert!(r1["closed_at"].is_string());
    assert!(r1["result"].get("in_progress").is_none());
    let (score, correct, reason) = db_score(app.pool(), &a1).await;
    assert_eq!(
        (score, correct, reason.as_deref()),
        (Some(50), Some(1), Some("manual"))
    );
    // room2 is still open: still no score anywhere in its item.
    let r2 = item_for(&list, &room2.id);
    assert_eq!(r2["result"]["status"], "waiting_result");
    assert!(r2["result"].get("score").is_none());
    let _ = a2;

    // Filter (FR-37).
    for (filter, expected) in [
        ("score_available", 1),
        ("waiting_result", 1),
        ("not_taken", 0),
    ] {
        let res = history(&app, &s1, Some(filter)).await;
        assert_eq!(res.status, StatusCode::OK, "{filter}");
        let list = items(&res);
        assert_eq!(list.len(), expected, "filter {filter}");
        assert!(list.iter().all(|i| i["result"]["status"] == filter));
    }
    let res = history(&app, &s1, Some("semua")).await;
    assert_eq!(
        res.status,
        StatusCode::BAD_REQUEST,
        "filter tidak dikenal ditolak"
    );

    // Detail with the score (FR-38), still without any key.
    let res = detail(&app, &s1, &room1.id).await;
    assert_eq!(res.status, StatusCode::OK);
    let text = String::from_utf8_lossy(&res.bytes);
    assert!(!text.contains("is_correct") && !text.contains("options"));
    let d = res.json.unwrap();
    assert_eq!(d["result"]["status"], "score_available");
    assert_eq!(d["result"]["score"], 50);

    // s2: "Tidak mengerjakan" for the closed room of their class, nothing else.
    let res = history(&app, &s2, None).await;
    assert_no_leak(&res, "riwayat tidak mengerjakan");
    let list = items(&res);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["room_id"], room1.id);
    assert_eq!(list[0]["result"]["status"], "not_taken");
    assert_eq!(
        list[0]["result"].as_object().unwrap().len(),
        1,
        "hanya `status`"
    );
    let res = history(&app, &s2, Some("not_taken")).await;
    assert_eq!(items(&res).len(), 1);
    let res = history(&app, &s2, Some("score_available")).await;
    assert!(items(&res).is_empty());
    let res = detail(&app, &s2, &room1.id).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_no_leak(&res, "detail tidak mengerjakan");
    assert_eq!(res.json.unwrap()["result"]["status"], "not_taken");
    // room2 is active: not part of s2's history.
    let res = detail(&app, &s2, &room2.id).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    // s3 (outside the target class) took room1: scored like anyone (ADR-06),
    // with 0 for no answers; room2 is not theirs.
    let res = history(&app, &s3, None).await;
    let list = items(&res);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["result"]["status"], "score_available");
    assert_eq!(list[0]["result"]["score"], 0);
    let res = detail(&app, &s3, &room2.id).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    // Nobody sees another student's attempt: s3's row for room1 is theirs.
    assert_eq!(list[0]["result"]["correct_count"], 0);
}

#[tokio::test]
async fn closing_the_room_while_a_student_works_ends_the_attempt_with_room_closed() {
    let app = TestApp::spawn().await;
    let teacher = teacher_with_assignment(&app, "guru.tutup7").await;
    let room = active_room(&app, &teacher, "UH ditutup").await;
    let s1 = student(&app, "siswa.t1", teacher.class_id).await;
    let (a1, sess1, q1, correct1) = start(&app, &s1, &room.code).await;
    assert_eq!(
        save(&app, &s1, &a1, &sess1, &q1, &correct1, 1).await.status,
        StatusCode::OK
    );

    let closed = close(&app, &teacher, &room.id).await;
    assert_eq!(closed["attempts_finalized"], 1);
    assert_eq!(closed["attempts_pending"], 0);

    // Every attempt request now says the exam was closed (PRD 8.3).
    let res = save(&app, &s1, &a1, &sess1, &q1, &correct1, 2).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("ATTEMPT_SUBMITTED"));
    assert_eq!(res.json.as_ref().unwrap()["submit_reason"], "room_closed");
    let res = submit(&app, &s1, &a1, &sess1).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.json.as_ref().unwrap()["submit_reason"], "room_closed");
    let res = state(&app, &s1, &a1, &sess1).await;
    assert_eq!(res.status, StatusCode::OK);
    let st = res.json.unwrap();
    assert_eq!(st["status"], "submitted");
    assert_eq!(st["submit_reason"], "room_closed");
    assert!(st.get("score").is_none());
    let res = app
        .send(TestRequest::get(&format!("/api/v1/student/rooms/{}", room.code)).session(&s1))
        .await;
    assert_eq!(
        res.status,
        StatusCode::NOT_FOUND,
        "room Ditutup → ROOM_UNAVAILABLE"
    );
    assert_eq!(res.code(), Some("ROOM_UNAVAILABLE"));

    // The history shows the score right away (FR-30), scored from the saved answer.
    let res = history(&app, &s1, None).await;
    let list = items(&res);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["result"]["status"], "score_available");
    assert_eq!(list[0]["result"]["score"], 50);
    assert_eq!(list[0]["result"]["submit_reason"], "room_closed");
}

#[tokio::test]
async fn an_open_attempt_in_a_closed_room_is_ended_on_the_next_request() {
    // The remainder of a big close (`docs/TRD.md` 6.7): the room is already
    // `closed` but some attempts have not been finalized yet.
    let app = TestApp::spawn().await;
    let teacher = teacher_with_assignment(&app, "guru.sisa").await;
    let room = active_room(&app, &teacher, "UH besar").await;
    let s1 = student(&app, "siswa.s1", teacher.class_id).await;
    let s2 = student(&app, "siswa.s2", teacher.class_id).await;
    let s3 = student(&app, "siswa.s3", teacher.class_id).await;
    let (a1, sess1, q1, correct1) = start(&app, &s1, &room.code).await;
    let (a2, sess2, _, _) = start(&app, &s2, &room.code).await;
    let (a3, _, _, _) = start(&app, &s3, &room.code).await;
    assert_eq!(
        save(&app, &s1, &a1, &sess1, &q1, &correct1, 1).await.status,
        StatusCode::OK
    );
    let room_id: Uuid = room.id.parse().unwrap();
    sqlx::query("UPDATE rooms SET status = 'closed', closed_at = now() WHERE id = $1")
        .bind(room_id)
        .execute(app.pool())
        .await
        .unwrap();

    // Autosave → ended now with room_closed.
    let res = save(&app, &s1, &a1, &sess1, &q1, &correct1, 2).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("ATTEMPT_SUBMITTED"));
    assert_eq!(res.json.as_ref().unwrap()["submit_reason"], "room_closed");
    let (score, _, reason) = db_score(app.pool(), &a1).await;
    assert_eq!((score, reason.as_deref()), (Some(50), Some("room_closed")));
    // State poll → ended now with room_closed.
    let res = state(&app, &s2, &a2, &sess2).await;
    assert_eq!(res.status, StatusCode::OK);
    let st = res.json.unwrap();
    assert_eq!(st["status"], "submitted");
    assert_eq!(st["submit_reason"], "room_closed");
    let (score, _, reason) = db_score(app.pool(), &a2).await;
    assert_eq!((score, reason.as_deref()), (Some(0), Some("room_closed")));
    // History → ended before it is reported, so the score is there.
    let res = history(&app, &s3, None).await;
    let list = items(&res);
    assert_eq!(list[0]["result"]["status"], "score_available");
    assert_eq!(list[0]["result"]["score"], 0);
    assert_eq!(list[0]["result"]["submit_reason"], "room_closed");
    let (_, _, reason) = db_score(app.pool(), &a3).await;
    assert_eq!(reason.as_deref(), Some("room_closed"));
}
