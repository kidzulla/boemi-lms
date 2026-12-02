//! `/admin/teaching-assignments` (FR-42) and `/admin/summary` (FR-41).

use axum::http::{Method, StatusCode};
use boemi_domain::auth::Role;
use boemi_test_support::{DEFAULT_PASSWORD, TestApp, TestRequest, UserBuilder, assert_role_matrix};
use serde_json::json;
use uuid::Uuid;

async fn admin(app: &TestApp) -> String {
    app.complete_setup().await;
    app.login("admin", DEFAULT_PASSWORD).await
}

async fn post_id(app: &TestApp, cookie: &str, path: &str, body: serde_json::Value) -> Uuid {
    let res = app
        .send(TestRequest::post(path).session(cookie).json(body))
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    res.str("id").parse().unwrap()
}

#[tokio::test]
async fn role_matrix() {
    let app = TestApp::spawn().await;
    assert_role_matrix(
        &app,
        app.router(),
        Method::GET,
        "/api/v1/admin/summary",
        None,
        &[Role::SuperAdmin],
    )
    .await;
    assert_role_matrix(
        &app,
        app.router(),
        Method::PUT,
        "/api/v1/admin/teaching-assignments",
        Some(json!({ "subject_id": Uuid::now_v7(), "assignments": [] })),
        &[Role::SuperAdmin],
    )
    .await;
}

#[tokio::test]
async fn assignments_are_replaced_atomically_and_validated() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let subject = post_id(
        &app,
        &cookie,
        "/api/v1/admin/subjects",
        json!({ "name": "Matematika" }),
    )
    .await;
    let c7a = post_id(
        &app,
        &cookie,
        "/api/v1/admin/classes",
        json!({ "name": "7A", "academic_year": "2026/2027" }),
    )
    .await;
    let c7b = post_id(
        &app,
        &cookie,
        "/api/v1/admin/classes",
        json!({ "name": "7B", "academic_year": "2026/2027" }),
    )
    .await;
    let budi = UserBuilder::new(Role::Teacher)
        .username("budi")
        .full_name("Budi Santoso")
        .insert(&app)
        .await;
    let inactive = UserBuilder::new(Role::Teacher)
        .username("nonaktif")
        .inactive()
        .insert(&app)
        .await;

    // Empty grid: two classes, no teachers, one option.
    let res = app
        .send(
            TestRequest::get(&format!(
                "/api/v1/admin/teaching-assignments?subject_id={subject}"
            ))
            .session(&cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.unwrap();
    assert_eq!(body["classes"].as_array().unwrap().len(), 2);
    assert_eq!(
        body["classes"][0]["teacher_ids"].as_array().unwrap().len(),
        0
    );
    assert_eq!(
        body["teachers"].as_array().unwrap().len(),
        1,
        "guru nonaktif tidak ditawarkan"
    );

    // Inactive teacher and unknown class are rejected per field.
    let res = app
        .send(
            TestRequest::put("/api/v1/admin/teaching-assignments")
                .session(&cookie)
                .json(json!({ "subject_id": subject, "assignments": [
                    { "class_id": c7a, "teacher_ids": [inactive.id] },
                    { "class_id": Uuid::now_v7(), "teacher_ids": [budi.id] }
                ] })),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("assignments[0].teacher_ids"),
        Some("Guru tidak aktif atau tidak ada")
    );
    assert_eq!(
        res.field_message("assignments[1].class_id"),
        Some("Kelas tidak aktif atau tidak ada")
    );

    let res = app
        .send(
            TestRequest::put("/api/v1/admin/teaching-assignments")
                .session(&cookie)
                .json(json!({ "subject_id": subject, "assignments": [
                    { "class_id": c7a, "teacher_ids": [budi.id] },
                    { "class_id": c7b, "teacher_ids": [budi.id, budi.id] }
                ] })),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.unwrap();
    assert_eq!(body["classes"][0]["teacher_ids"][0], budi.id.to_string());
    assert_eq!(
        body["classes"][1]["teacher_ids"].as_array().unwrap().len(),
        1,
        "duplikat dirapikan"
    );

    // Replacing with one class drops the other (atomic replace).
    let res = app
        .send(
            TestRequest::put("/api/v1/admin/teaching-assignments")
                .session(&cookie)
                .json(json!({ "subject_id": subject, "assignments": [{ "class_id": c7a, "teacher_ids": [budi.id] }] })),
        )
        .await;
    let body = res.json.unwrap();
    assert_eq!(
        body["classes"][1]["teacher_ids"].as_array().unwrap().len(),
        0
    );

    // Teacher list shows the assignment and the summary counts the gap.
    let res = app
        .send(TestRequest::get("/api/v1/admin/teachers").session(&cookie))
        .await;
    let items = res.json.unwrap()["items"].clone();
    let budi_item = items
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["username"] == "budi")
        .unwrap();
    assert_eq!(budi_item["teaching"][0]["subject_name"], "Matematika");
    assert_eq!(budi_item["teaching"][0]["class_names"][0], "7A");

    let res = app
        .send(TestRequest::get("/api/v1/admin/summary").session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let body = res.json.unwrap();
    assert_eq!(body["teachers_active"], 1);
    assert_eq!(body["teachers_inactive"], 1);
    assert_eq!(body["classes_active"], 2);
    assert_eq!(body["subjects_active"], 1);
    assert_eq!(body["active_rooms"], 0);
    assert_eq!(body["checklist"]["classes_without_assignment"], 1);
    assert_eq!(body["checklist"]["profile_done"], false);
}
