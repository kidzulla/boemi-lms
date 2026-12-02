//! S9 release gate (`docs/TRD.md` 9 "Uji kebocoran", 14 S9): one sweep over
//! every student endpoint along a full exam (lookup → start → autosave →
//! state → violation → submit → history) asserting the answer key and the
//! score never reach the student before the room is `closed`, plus the
//! identical `404 ROOM_UNAVAILABLE` for missing, draft and closed rooms.
//! Complements the per-slice checks in `student_exam.rs`,
//! `student_resilience.rs` and `student_history.rs`.

use axum::http::StatusCode;
use boemi_domain::auth::Role;
use boemi_test_support::{
    TeacherFixture, TestApp, TestRequest, TestResponse, UserBuilder, teacher_with_assignment,
};
use serde_json::json;

async fn room(
    app: &TestApp,
    teacher: &TeacherFixture,
    title: &str,
    activate: bool,
) -> (String, String) {
    let res = app
        .send(
            TestRequest::post("/api/v1/teacher/rooms")
                .session(&teacher.cookie)
                .json(json!({
                    "title": title,
                    "subject_id": teacher.subject_id,
                    "target_class_ids": [teacher.class_id],
                    "duration_minutes": 30,
                    "shuffle_questions": true,
                    "shuffle_options": true,
                })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let body = res.json.unwrap();
    let id = body["id"].as_str().unwrap().to_owned();
    let code = body["code"].as_str().unwrap().to_owned();
    for i in 0..3usize {
        let res = app
            .send(
                TestRequest::post(&format!("/api/v1/teacher/rooms/{id}/questions"))
                    .session(&teacher.cookie)
                    .json(json!({
                        "body": format!("Soal {}", i + 1),
                        "options": [
                            { "body": "Benar", "is_correct": true },
                            { "body": "Salah 1", "is_correct": false },
                            { "body": "Salah 2", "is_correct": false },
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
    (id, code)
}

async fn close(app: &TestApp, teacher: &TeacherFixture, room_id: &str) {
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/teacher/rooms/{room_id}/close"))
                .session(&teacher.cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
}

/// No key and no score in a student response before `closed`.
fn assert_no_leak(res: &TestResponse, what: &str) {
    let text = String::from_utf8_lossy(&res.bytes);
    for forbidden in [
        "is_correct",
        "\"score\"",
        "correct_count",
        "answer_key",
        "Benar\",\"is",
    ] {
        assert!(
            !text.contains(forbidden),
            "{what} membocorkan `{forbidden}`: {text}"
        );
    }
}

#[tokio::test]
async fn no_student_endpoint_leaks_key_or_score_before_closed() {
    let app = TestApp::spawn().await;
    let teacher = teacher_with_assignment(&app, "guru.rilis").await;
    let (room_id, code) = room(&app, &teacher, "Gerbang rilis", true).await;
    UserBuilder::new(Role::Student)
        .username("siswa.rilis")
        .nisn("0099000001")
        .class_id(teacher.class_id)
        .insert(&app)
        .await;
    let cookie = app
        .login("siswa.rilis", boemi_test_support::DEFAULT_PASSWORD)
        .await;

    let res = app
        .send(TestRequest::get(&format!("/api/v1/student/rooms/{code}")).session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_no_leak(&res, "info room");

    let res = app
        .send(TestRequest::post(&format!("/api/v1/student/rooms/{code}/attempt")).session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_no_leak(&res, "mulai ujian");
    let body = res.json.clone().unwrap();
    let attempt = body["attempt_id"].as_str().unwrap().to_owned();
    let session = body["session_id"].as_str().unwrap().to_owned();
    let questions = body["questions"].as_array().unwrap().clone();
    assert_eq!(questions.len(), 3);

    // Resume returns the same payload shape: check it too.
    let res = app
        .send(TestRequest::post(&format!("/api/v1/student/rooms/{code}/attempt")).session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_no_leak(&res, "lanjutkan ujian");
    let session = res.json.as_ref().unwrap()["session_id"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or(session);

    for (seq, q) in questions.iter().enumerate() {
        let qid = q["id"].as_str().unwrap();
        let option = q["options"][0]["id"].as_str().unwrap();
        let res = app
            .send(
                TestRequest::put(&format!("/api/v1/student/attempts/{attempt}/answers/{qid}"))
                    .session(&cookie)
                    .header("x-attempt-session", &session)
                    .json(json!({ "option_id": option, "client_seq": seq + 1 })),
            )
            .await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
        assert_no_leak(&res, "autosave");
    }

    let res = app
        .send(
            TestRequest::get(&format!("/api/v1/student/attempts/{attempt}/state"))
                .session(&cookie)
                .header("x-attempt-session", &session),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_no_leak(&res, "state");

    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/student/attempts/{attempt}/violations"))
                .session(&cookie)
                .header("x-attempt-session", &session)
                .json(json!({ "kind": "page_closed" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_no_leak(&res, "pelanggaran");

    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/student/attempts/{attempt}/submit"))
                .session(&cookie)
                .header("x-attempt-session", &session),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_no_leak(&res, "submit");

    let res = app
        .send(TestRequest::get("/api/v1/student/history").session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_no_leak(&res, "riwayat");
    let res = app
        .send(TestRequest::get(&format!("/api/v1/student/history/{room_id}")).session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_no_leak(&res, "detail riwayat");

    // After `closed` the score appears (proves the check above is meaningful),
    // but the key still never does.
    close(&app, &teacher, &room_id).await;
    let res = app
        .send(TestRequest::get(&format!("/api/v1/student/history/{room_id}")).session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let text = String::from_utf8_lossy(&res.bytes);
    assert!(
        text.contains("\"score\""),
        "nilai muncul setelah ditutup: {text}"
    );
    assert!(
        !text.contains("is_correct"),
        "kunci tetap tidak bocor: {text}"
    );
}

#[tokio::test]
async fn unavailable_rooms_are_indistinguishable() {
    let app = TestApp::spawn().await;
    let teacher = teacher_with_assignment(&app, "guru.rilis2").await;
    let (_, draft_code) = room(&app, &teacher, "Masih draf", false).await;
    let (closed_id, closed_code) = room(&app, &teacher, "Sudah ditutup", true).await;
    close(&app, &teacher, &closed_id).await;
    UserBuilder::new(Role::Student)
        .username("siswa.rilis2")
        .nisn("0099000002")
        .class_id(teacher.class_id)
        .insert(&app)
        .await;
    let cookie = app
        .login("siswa.rilis2", boemi_test_support::DEFAULT_PASSWORD)
        .await;

    let missing = "ZZZZZZ".to_owned();
    let mut bodies = Vec::new();
    for code in [&missing, &draft_code, &closed_code] {
        for (method_post, path) in [
            (false, format!("/api/v1/student/rooms/{code}")),
            (true, format!("/api/v1/student/rooms/{code}/attempt")),
        ] {
            let req = if method_post {
                TestRequest::post(&path)
            } else {
                TestRequest::get(&path)
            };
            let res = app.send(req.session(&cookie)).await;
            assert_eq!(res.status, StatusCode::NOT_FOUND, "{path}: {:?}", res.json);
            assert_eq!(res.code(), Some("ROOM_UNAVAILABLE"), "{path}");
            let mut body = res.json.unwrap();
            // request ids differ per request by design
            if let Some(obj) = body.as_object_mut() {
                obj.remove("request_id");
            }
            bodies.push(body);
        }
    }
    assert!(
        bodies.windows(2).all(|w| w[0] == w[1]),
        "badan respons harus identik: {bodies:?}"
    );
}
