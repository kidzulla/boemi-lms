//! `/teacher/rooms*` (FR-01–FR-04, FR-08, FR-39): create with Room ID,
//! assignment limits, ownership, list filters, settings update only in draft.

use axum::http::{Method, StatusCode};
use boemi_domain::{auth::Role, rooms::RoomCode};
use boemi_test_support::{
    TestApp, TestRequest, assign, seed_class, seed_subject, teacher_with_assignment,
};
use serde_json::{Value, json};
use uuid::Uuid;

fn room_body(subject_id: Uuid, targets: &[Uuid]) -> Value {
    json!({
        "title": "Ulangan Harian 1",
        "subject_id": subject_id,
        "target_class_ids": targets,
        "start_label_at": "2026-11-20T00:00:00Z",
        "end_label_at": "2026-11-20T02:00:00Z",
        "duration_minutes": 60,
        "shuffle_questions": true,
        "shuffle_options": false,
    })
}

async fn create_room(app: &TestApp, cookie: &str, body: Value) -> Value {
    let res = app
        .send(
            TestRequest::post("/api/v1/teacher/rooms")
                .session(cookie)
                .json(body),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    res.json.unwrap()
}

// Role matrices are split across tests: each login counts against the
// 10/minute limiter of one TestApp.
#[tokio::test]
async fn only_teachers_reach_assignments_list_and_create() {
    let app = TestApp::spawn().await;
    let subject = seed_subject(&app, "Matematika").await;
    assert_role_matrix_teacher(&app, Method::GET, "/api/v1/teacher/assignments", None).await;
    assert_role_matrix_teacher(&app, Method::GET, "/api/v1/teacher/rooms", None).await;
    assert_role_matrix_teacher(
        &app,
        Method::POST,
        "/api/v1/teacher/rooms",
        Some(room_body(subject, &[])),
    )
    .await;
}

#[tokio::test]
async fn only_teachers_reach_detail_update_and_preview() {
    let app = TestApp::spawn().await;
    let detail = format!("/api/v1/teacher/rooms/{}", Uuid::now_v7());
    assert_role_matrix_teacher(&app, Method::GET, &detail, None).await;
    assert_role_matrix_teacher(&app, Method::PATCH, &detail, Some(json!({ "title": "x" }))).await;
    assert_role_matrix_teacher(&app, Method::GET, &format!("{detail}/preview"), None).await;
}

async fn assert_role_matrix_teacher(
    app: &TestApp,
    method: Method,
    path: &str,
    body: Option<Value>,
) {
    boemi_test_support::assert_role_matrix(app, app.router(), method, path, body, &[Role::Teacher])
        .await;
}

#[tokio::test]
async fn assignments_list_only_active_subject_and_classes() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.a").await;
    let other_class = seed_class(&app, "7Z", "2026/2027").await;
    assign(&app, t.teacher_id, t.subject_id, other_class).await;
    let res = app
        .send(TestRequest::get("/api/v1/teacher/assignments").session(&t.cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let items = res.json.unwrap()["items"].as_array().unwrap().clone();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["subject"]["id"], t.subject_id.to_string());
    assert_eq!(items[0]["classes"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn create_room_issues_room_id_and_returns_draft() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.b").await;
    let room = create_room(&app, &t.cookie, room_body(t.subject_id, &[t.class_id])).await;

    let code = room["code"].as_str().unwrap();
    assert_eq!(code.len(), 6);
    assert!(
        RoomCode::parse(code).is_some(),
        "Room ID harus dari alfabet 31 simbol: {code}"
    );
    assert!(!code.chars().any(|c| "O0I1L".contains(c)));
    assert_eq!(room["link"], format!("/r/{code}"));
    assert_eq!(room["status"], "draft");
    assert_eq!(room["question_count"], 0);
    assert_eq!(room["questions_editable"], true);
    assert_eq!(room["target_classes"][0]["id"], t.class_id.to_string());
    assert_eq!(
        room["progress"]["expected"], 0,
        "kelas sasaran ada tapi belum ada siswa"
    );
    assert_eq!(room["average_score"], Value::Null);
    assert_eq!(room["subject"]["id"], t.subject_id.to_string());
    assert_eq!(room["shuffle_questions"], true);
    assert_eq!(room["start_label_at"], "2026-11-20T00:00:00Z");

    // Without target classes: expected is null (ADR-06).
    let room2 = create_room(&app, &t.cookie, room_body(t.subject_id, &[])).await;
    assert_eq!(room2["progress"]["expected"], Value::Null);
    assert_ne!(room2["code"], room["code"]);

    // Audit log entry exists.
    let n: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE action = 'room.created'")
            .fetch_one(app.pool())
            .await
            .unwrap();
    assert_eq!(n, 2);
}

#[tokio::test]
async fn create_room_rejects_subjects_and_classes_not_taught() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.c").await;
    let foreign_subject = seed_subject(&app, "IPA").await;
    let foreign_class = seed_class(&app, "9Z", "2026/2027").await;

    let res = app
        .send(
            TestRequest::post("/api/v1/teacher/rooms")
                .session(&t.cookie)
                .json(room_body(foreign_subject, &[])),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("subject_id"),
        Some("Pilih mata pelajaran yang kamu ampu.")
    );

    let res = app
        .send(
            TestRequest::post("/api/v1/teacher/rooms")
                .session(&t.cookie)
                .json(room_body(t.subject_id, &[t.class_id, foreign_class])),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("target_class_ids"),
        Some("Pilih kelas yang kamu ampu untuk mata pelajaran ini.")
    );

    // Domain rules: title, duration, labels.
    let res = app
        .send(
            TestRequest::post("/api/v1/teacher/rooms")
                .session(&t.cookie)
                .json(json!({
                    "title": " ",
                    "subject_id": t.subject_id,
                    "duration_minutes": 300,
                    "start_label_at": "2026-11-20T02:00:00Z",
                    "end_label_at": "2026-11-20T01:00:00Z",
                })),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.field_message("title"), Some("Wajib diisi"));
    assert_eq!(
        res.field_message("duration_minutes"),
        Some("Durasi 5–240 menit")
    );
    assert!(res.field_message("end_label_at").is_some());
}

#[tokio::test]
async fn list_filters_by_status_and_subject_and_hides_other_teachers() {
    let app = TestApp::spawn().await;
    let a = teacher_with_assignment(&app, "guru.d").await;
    let b = teacher_with_assignment(&app, "guru.e").await;
    let mine = create_room(&app, &a.cookie, room_body(a.subject_id, &[])).await;
    create_room(&app, &b.cookie, room_body(b.subject_id, &[])).await;

    let res = app
        .send(TestRequest::get("/api/v1/teacher/rooms").session(&a.cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let body = res.json.unwrap();
    assert_eq!(body["meta"]["total"], 1);
    assert_eq!(body["items"][0]["id"], mine["id"]);

    let res = app
        .send(TestRequest::get("/api/v1/teacher/rooms?status=active").session(&a.cookie))
        .await;
    assert_eq!(res.json.unwrap()["meta"]["total"], 0);
    let res = app
        .send(
            TestRequest::get(&format!(
                "/api/v1/teacher/rooms?status=draft&subject_id={}",
                a.subject_id
            ))
            .session(&a.cookie),
        )
        .await;
    assert_eq!(res.json.unwrap()["meta"]["total"], 1);
    let res = app
        .send(
            TestRequest::get(&format!(
                "/api/v1/teacher/rooms?subject_id={}",
                b.subject_id
            ))
            .session(&a.cookie),
        )
        .await;
    assert_eq!(res.json.unwrap()["meta"]["total"], 0);
    let res = app
        .send(TestRequest::get("/api/v1/teacher/rooms?status=bogus").session(&a.cookie))
        .await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn detail_update_and_ownership() {
    let app = TestApp::spawn().await;
    let a = teacher_with_assignment(&app, "guru.f").await;
    let b = teacher_with_assignment(&app, "guru.g").await;
    let room = create_room(&app, &a.cookie, room_body(a.subject_id, &[a.class_id])).await;
    let id = room["id"].as_str().unwrap();
    let path = format!("/api/v1/teacher/rooms/{id}");

    // Other teacher: 403 FORBIDDEN for detail, patch, preview (TRD 12.1).
    for req in [
        TestRequest::get(&path),
        TestRequest::patch(&path).json(json!({ "title": "Curi" })),
        TestRequest::get(&format!("{path}/preview")),
    ] {
        let res = app.send(req.session(&b.cookie)).await;
        assert_eq!(res.status, StatusCode::FORBIDDEN, "{:?}", res.json);
        assert_eq!(res.code(), Some("FORBIDDEN"));
    }
    let res = app.send(TestRequest::get(&path).session(&a.cookie)).await;
    assert_eq!(
        res.json.unwrap()["title"],
        "Ulangan Harian 1",
        "tidak berubah"
    );
    let res = app
        .send(
            TestRequest::get(&format!("/api/v1/teacher/rooms/{}", Uuid::now_v7()))
                .session(&a.cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.message(), Some("Room tidak ditemukan"));

    // Owner: partial update keeps untouched fields; null clears a label.
    let res = app
        .send(TestRequest::patch(&path).session(&a.cookie).json(
            json!({ "title": "  UH 1 revisi ", "end_label_at": null, "target_class_ids": [] }),
        ))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let updated = res.json.unwrap();
    assert_eq!(updated["title"], "UH 1 revisi");
    assert_eq!(updated["duration_minutes"], 60);
    assert_eq!(updated["start_label_at"], "2026-11-20T00:00:00Z");
    assert_eq!(updated["end_label_at"], Value::Null);
    assert_eq!(updated["target_classes"].as_array().unwrap().len(), 0);
    assert_eq!(updated["code"], room["code"], "Room ID tidak berubah");

    // Not a draft anymore → ROOM_LOCKED for settings.
    sqlx::query(
        "UPDATE rooms SET status = 'active', locked_at = now(), activated_at = now() WHERE id = $1",
    )
    .bind(Uuid::parse_str(id).unwrap())
    .execute(app.pool())
    .await
    .unwrap();
    let res = app
        .send(
            TestRequest::patch(&path)
                .session(&a.cookie)
                .json(json!({ "title": "x" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("ROOM_LOCKED"));
    assert_eq!(
        res.message(),
        Some("Pengaturan room tidak bisa diubah setelah diaktifkan")
    );
    let res = app.send(TestRequest::get(&path).session(&a.cookie)).await;
    assert_eq!(res.json.unwrap()["questions_editable"], false);
}
