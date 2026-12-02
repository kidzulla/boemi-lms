//! `/admin/subjects` (FR-42, ADR-13).

use axum::http::{Method, StatusCode};
use boemi_domain::auth::Role;
use boemi_test_support::{DEFAULT_PASSWORD, TestApp, TestRequest, UserBuilder, assert_role_matrix};
use serde_json::json;
use uuid::Uuid;

async fn admin(app: &TestApp) -> String {
    app.complete_setup().await;
    app.login("admin", DEFAULT_PASSWORD).await
}

async fn create_subject(app: &TestApp, cookie: &str, name: &str) -> Uuid {
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/subjects")
                .session(cookie)
                .json(json!({ "name": name })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    res.str("id").parse().unwrap()
}

#[tokio::test]
async fn only_super_admin_can_manage_subjects() {
    let app = TestApp::spawn().await;
    assert_role_matrix(
        &app,
        app.router(),
        Method::POST,
        "/api/v1/admin/subjects",
        Some(json!({ "name": "Matematika" })),
        &[Role::SuperAdmin],
    )
    .await;
}

#[tokio::test]
async fn duplicate_names_and_archive_restore() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let id = create_subject(&app, &cookie, "IPA").await;

    let res = app
        .send(
            TestRequest::post("/api/v1/admin/subjects")
                .session(&cookie)
                .json(json!({ "name": "ipa " })),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("name"),
        Some("Mata pelajaran IPA sudah ada.")
    );

    app.send(TestRequest::post(&format!("/api/v1/admin/subjects/{id}/archive")).session(&cookie))
        .await;
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/subjects")
                .session(&cookie)
                .json(json!({ "name": "IPA" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("NAME_IN_ARCHIVE"));
    assert_eq!(res.str("archived_id"), id.to_string());
    assert_eq!(res.message(), Some("IPA sudah ada di arsip"));

    let res = app
        .send(TestRequest::post(&format!("/api/v1/admin/subjects/{id}/restore")).session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert!(res.json.as_ref().unwrap()["archived_at"].is_null());

    let res = app
        .send(TestRequest::get("/api/v1/admin/subjects?status=all").session(&cookie))
        .await;
    assert_eq!(res.json.as_ref().unwrap()["meta"]["total"], 1);
}

#[tokio::test]
async fn in_use_subject_cannot_be_deleted() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let subject = create_subject(&app, &cookie, "Matematika").await;
    let unused = create_subject(&app, &cookie, "Prakarya").await;
    let teacher = UserBuilder::new(Role::Teacher)
        .username("guru.mtk")
        .insert(&app)
        .await;
    let class_res = app
        .send(
            TestRequest::post("/api/v1/admin/classes")
                .session(&cookie)
                .json(json!({ "name": "7A", "academic_year": "2026/2027" })),
        )
        .await;
    let class_id = class_res.str("id").to_owned();
    let res = app
        .send(
            TestRequest::put("/api/v1/admin/teaching-assignments")
                .session(&cookie)
                .json(json!({ "subject_id": subject, "assignments": [{ "class_id": class_id, "teacher_ids": [teacher.id] }] })),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);

    let res = app
        .send(TestRequest::delete(&format!("/api/v1/admin/subjects/{subject}")).session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("IN_USE"));

    let res = app
        .send(TestRequest::delete(&format!("/api/v1/admin/subjects/{unused}")).session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);

    let res = app
        .send(TestRequest::get(&format!("/api/v1/admin/subjects/{subject}")).session(&cookie))
        .await;
    assert_eq!(res.json.as_ref().unwrap()["teachers"], 1);
    assert_eq!(res.json.as_ref().unwrap()["classes_assigned"], 1);
    assert_eq!(res.json.as_ref().unwrap()["classes_total"], 1);
}
