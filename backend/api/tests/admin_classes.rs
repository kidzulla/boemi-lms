//! `/admin/classes` (FR-42, ADR-13): CRUD, IN_USE, NAME_IN_ARCHIVE + restore.

use axum::http::{Method, StatusCode};
use boemi_domain::auth::Role;
use boemi_test_support::{DEFAULT_PASSWORD, TestApp, TestRequest, UserBuilder, assert_role_matrix};
use serde_json::json;
use uuid::Uuid;

async fn admin(app: &TestApp) -> String {
    app.complete_setup().await;
    app.login("admin", DEFAULT_PASSWORD).await
}

async fn create_class(app: &TestApp, cookie: &str, name: &str, year: &str) -> Uuid {
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/classes")
                .session(cookie)
                .json(json!({ "name": name, "academic_year": year })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    res.str("id").parse().unwrap()
}

#[tokio::test]
async fn only_super_admin_can_manage_classes() {
    let app = TestApp::spawn().await;
    assert_role_matrix(
        &app,
        app.router(),
        Method::GET,
        "/api/v1/admin/classes",
        None,
        &[Role::SuperAdmin],
    )
    .await;
    assert_role_matrix(
        &app,
        app.router(),
        Method::POST,
        "/api/v1/admin/classes",
        Some(json!({ "name": "7A", "academic_year": "2026/2027" })),
        &[Role::SuperAdmin],
    )
    .await;
}

#[tokio::test]
async fn create_list_update_and_validation() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;

    let id = create_class(&app, &cookie, " 7A ", "2026/2027").await;
    let res = app
        .send(TestRequest::get("/api/v1/admin/classes").session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let items = res.json.as_ref().unwrap()["items"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["name"], "7A", "nama dipangkas");
    assert_eq!(items[0]["in_use"], false);
    assert_eq!(items[0]["active_students"], 0);
    assert_eq!(res.json.as_ref().unwrap()["count_active"], 1);
    assert_eq!(res.json.as_ref().unwrap()["meta"]["total"], 1);

    // Duplicate (case-insensitive) in the same year → VALIDATION_ERROR on `name`.
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/classes")
                .session(&cookie)
                .json(json!({ "name": "7a", "academic_year": "2026/2027" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.code(), Some("VALIDATION_ERROR"));
    assert_eq!(
        res.field_message("name"),
        Some("Kelas 7a sudah ada di tahun ajaran 2026/2027.")
    );

    // Same name in another year is fine; bad year format is not.
    create_class(&app, &cookie, "7A", "2027/2028").await;
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/classes")
                .session(&cookie)
                .json(json!({ "name": "", "academic_year": "2026" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.field_message("name"), Some("Wajib diisi"));
    assert!(res.field_message("academic_year").is_some());

    // Rename.
    let res = app
        .send(
            TestRequest::patch(&format!("/api/v1/admin/classes/{id}"))
                .session(&cookie)
                .json(json!({ "name": "7B" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.str("name"), "7B");

    // Search + unknown id.
    let res = app
        .send(TestRequest::get("/api/v1/admin/classes?q=7b").session(&cookie))
        .await;
    assert_eq!(res.json.as_ref().unwrap()["meta"]["total"], 1);
    let res = app
        .send(
            TestRequest::get(&format!("/api/v1/admin/classes/{}", Uuid::now_v7())).session(&cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn delete_unused_but_in_use_is_rejected_and_archive_offered() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let unused = create_class(&app, &cookie, "9D", "2026/2027").await;
    let used = create_class(&app, &cookie, "7C", "2026/2027").await;
    UserBuilder::new(Role::Student)
        .username("siswa.7c")
        .nisn("0112345671")
        .class_id(used)
        .insert(&app)
        .await;

    let res = app
        .send(TestRequest::delete(&format!("/api/v1/admin/classes/{unused}")).session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);

    let res = app
        .send(TestRequest::get(&format!("/api/v1/admin/classes/{used}")).session(&cookie))
        .await;
    assert_eq!(res.json.as_ref().unwrap()["in_use"], true);
    assert_eq!(res.json.as_ref().unwrap()["active_students"], 1);

    let res = app
        .send(TestRequest::delete(&format!("/api/v1/admin/classes/{used}")).session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("IN_USE"));
    assert_eq!(
        res.message(),
        Some("Kelas ini sudah dipakai. Arsipkan saja supaya riwayat nilai tetap aman.")
    );

    // Archiving is always allowed and idempotent; the row leaves the active list.
    for _ in 0..2 {
        let res = app
            .send(
                TestRequest::post(&format!("/api/v1/admin/classes/{used}/archive"))
                    .session(&cookie),
            )
            .await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
        assert!(res.json.as_ref().unwrap()["archived_at"].is_string());
    }
    let res = app
        .send(TestRequest::get("/api/v1/admin/classes?status=archived").session(&cookie))
        .await;
    assert_eq!(res.json.as_ref().unwrap()["meta"]["total"], 1);
    assert_eq!(res.json.as_ref().unwrap()["count_active"], 0);
    assert_eq!(res.json.as_ref().unwrap()["count_archived"], 1);
}

#[tokio::test]
async fn archived_name_conflict_offers_restore() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let id = create_class(&app, &cookie, "9E", "2026/2027").await;
    app.send(TestRequest::post(&format!("/api/v1/admin/classes/{id}/archive")).session(&cookie))
        .await;

    let res = app
        .send(
            TestRequest::post("/api/v1/admin/classes")
                .session(&cookie)
                .json(json!({ "name": "9e", "academic_year": "2026/2027" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("NAME_IN_ARCHIVE"));
    assert_eq!(res.str("archived_id"), id.to_string());
    assert_eq!(
        res.message(),
        Some("Kelas 9E (2026/2027) sudah ada di arsip")
    );

    let res = app
        .send(TestRequest::post(&format!("/api/v1/admin/classes/{id}/restore")).session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert!(res.json.as_ref().unwrap()["archived_at"].is_null());

    // While archived, a rename of another class onto that name is refused
    // with the same NAME_IN_ARCHIVE so the UI can offer "Pulihkan".
    app.send(TestRequest::post(&format!("/api/v1/admin/classes/{id}/archive")).session(&cookie))
        .await;
    let other = create_class(&app, &cookie, "9F", "2026/2027").await;
    let res = app
        .send(
            TestRequest::patch(&format!("/api/v1/admin/classes/{other}"))
                .session(&cookie)
                .json(json!({ "name": "9E" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("NAME_IN_ARCHIVE"));

    // Every mutation is audited.
    let actions: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM audit_logs WHERE entity = 'class' ORDER BY created_at",
    )
    .fetch_all(app.pool())
    .await
    .unwrap();
    assert!(actions.contains(&"class.created".to_owned()));
    assert!(actions.contains(&"class.archived".to_owned()));
    assert!(actions.contains(&"class.restored".to_owned()));
}
