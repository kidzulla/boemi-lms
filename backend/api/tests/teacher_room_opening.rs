//! "Pembukaan" (`rooms.opening_text`, migration 0007): optional opening text
//! a teacher writes for students. Round-trips through create, update,
//! duplicate and preview, is validated (≤ 1.000 characters, trimmed, blank =
//! none), and reaches the student info page before Mulai.

use axum::http::StatusCode;
use boemi_domain::auth::Role;
use boemi_test_support::{TestApp, TestRequest, UserBuilder, teacher_with_assignment};
use serde_json::{Value, json};

const OPENING: &str = "Baca setiap soal dengan teliti. Selamat mengerjakan.";

async fn create(app: &TestApp, cookie: &str, body: Value) -> (StatusCode, Value) {
    let res = app
        .send(
            TestRequest::post("/api/v1/teacher/rooms")
                .session(cookie)
                .json(body),
        )
        .await;
    (res.status, res.json.unwrap_or(Value::Null))
}

fn room_body(subject_id: uuid::Uuid, opening: Value) -> Value {
    json!({
        "title": "Kuis Pembukaan",
        "subject_id": subject_id,
        "duration_minutes": 30,
        "opening_text": opening,
    })
}

#[tokio::test]
async fn opening_text_round_trips_through_create_update_duplicate_and_preview() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.buka").await;

    let (status, room) = create(
        &app,
        &t.cookie,
        room_body(t.subject_id, json!(format!("  {OPENING}\n "))),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{room:?}");
    assert_eq!(room["opening_text"], OPENING, "dipangkas");
    let id = room["id"].as_str().unwrap().to_owned();
    let path = format!("/api/v1/teacher/rooms/{id}");

    // Detail and preview expose it (05 Pratinjau).
    let res = app.send(TestRequest::get(&path).session(&t.cookie)).await;
    assert_eq!(res.json.unwrap()["opening_text"], OPENING);
    let res = app
        .send(TestRequest::get(&format!("{path}/preview")).session(&t.cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let preview = res.json.unwrap();
    assert_eq!(preview["room"]["opening_text"], OPENING);
    assert!(preview["room"]["target_classes"].is_array());

    // PATCH without the field keeps it.
    let res = app
        .send(
            TestRequest::patch(&path)
                .session(&t.cookie)
                .json(json!({ "title": "Kuis Pembukaan 2" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.json.unwrap()["opening_text"], OPENING);

    // Duplicate copies it.
    let res = app
        .send(TestRequest::post(&format!("{path}/duplicate")).session(&t.cookie))
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    assert_eq!(res.json.unwrap()["opening_text"], OPENING);

    // A new value replaces it; blank and null clear it.
    let res = app
        .send(
            TestRequest::patch(&path)
                .session(&t.cookie)
                .json(json!({ "opening_text": "Teks baru" })),
        )
        .await;
    assert_eq!(res.json.unwrap()["opening_text"], "Teks baru");
    let res = app
        .send(
            TestRequest::patch(&path)
                .session(&t.cookie)
                .json(json!({ "opening_text": "   " })),
        )
        .await;
    assert_eq!(res.json.unwrap()["opening_text"], Value::Null);
    let res = app
        .send(
            TestRequest::patch(&path)
                .session(&t.cookie)
                .json(json!({ "opening_text": "Lagi" })),
        )
        .await;
    assert_eq!(res.json.unwrap()["opening_text"], "Lagi");
    let res = app
        .send(
            TestRequest::patch(&path)
                .session(&t.cookie)
                .json(json!({ "opening_text": null })),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json.unwrap()["opening_text"], Value::Null);

    // Omitted on create = none.
    let (status, room) = create(
        &app,
        &t.cookie,
        json!({ "title": "Tanpa pembukaan", "subject_id": t.subject_id, "duration_minutes": 30 }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(room["opening_text"], Value::Null);
}

#[tokio::test]
async fn opening_text_longer_than_1000_characters_is_rejected() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.panjang").await;

    let max = "a".repeat(1000);
    let (status, room) = create(&app, &t.cookie, room_body(t.subject_id, json!(max))).await;
    assert_eq!(status, StatusCode::CREATED, "tepat 1.000 karakter boleh");
    let id = room["id"].as_str().unwrap().to_owned();

    let long = "é".repeat(1001);
    let (status, body) = create(&app, &t.cookie, room_body(t.subject_id, json!(long))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["code"], "VALIDATION_ERROR");
    assert_eq!(body["fields"][0]["field"], "opening_text");
    assert_eq!(body["fields"][0]["message"], "Maksimal 1.000 karakter");

    let res = app
        .send(
            TestRequest::patch(&format!("/api/v1/teacher/rooms/{id}"))
                .session(&t.cookie)
                .json(json!({ "opening_text": long })),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.json.unwrap()["fields"][0]["field"], "opening_text");
}

#[tokio::test]
async fn student_info_page_shows_the_opening_text() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.info").await;
    let (status, room) = create(&app, &t.cookie, room_body(t.subject_id, json!(OPENING))).await;
    assert_eq!(status, StatusCode::CREATED);
    let id = room["id"].as_str().unwrap().to_owned();
    let code = room["code"].as_str().unwrap().to_owned();
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/teacher/rooms/{id}/questions"))
                .session(&t.cookie)
                .json(json!({
                    "body": "1 + 1 = …",
                    "options": [
                        { "body": "2", "is_correct": true },
                        { "body": "3", "is_correct": false },
                    ]
                })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let res = app
        .send(TestRequest::post(&format!("/api/v1/teacher/rooms/{id}/activate")).session(&t.cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);

    UserBuilder::new(Role::Student)
        .username("siswa.buka")
        .nisn("0099887766")
        .class_id(t.class_id)
        .insert(&app)
        .await;
    let cookie = app
        .login("siswa.buka", boemi_test_support::DEFAULT_PASSWORD)
        .await;
    let res = app
        .send(TestRequest::get(&format!("/api/v1/student/rooms/{code}")).session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.json.unwrap()["opening_text"], OPENING);
}
