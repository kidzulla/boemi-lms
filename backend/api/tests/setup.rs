//! `GET /setup/status` and `POST /setup` against a real Postgres (ADR-08).

use axum::http::StatusCode;
use boemi_test_support::{DEFAULT_PASSWORD, SETUP_TOKEN, TestApp, TestRequest};
use serde_json::json;

fn valid_body() -> serde_json::Value {
    json!({
        "setup_token": SETUP_TOKEN,
        "school_name": "SMP Nusantara 1",
        "admin_full_name": "Operator Sekolah",
        "admin_username": "admin",
        "admin_password": DEFAULT_PASSWORD,
    })
}

#[tokio::test]
async fn status_flips_after_successful_setup() {
    let app = TestApp::spawn().await;

    let before = app.send(TestRequest::get("/api/v1/setup/status")).await;
    assert_eq!(before.status, StatusCode::OK);
    assert_eq!(before.json.unwrap()["setup_done"], false);

    let created = app
        .send(TestRequest::post("/api/v1/setup").json(valid_body()))
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{:?}", created.json);
    let body = created.json.unwrap();
    assert_eq!(body["school_name"], "SMP Nusantara 1");
    assert_eq!(body["admin_username"], "admin");

    let after = app.send(TestRequest::get("/api/v1/setup/status")).await;
    assert_eq!(after.json.unwrap()["setup_done"], true);

    // Profil sekolah + super admin + audit log tercatat.
    let name: String = sqlx::query_scalar("SELECT name FROM school_profile WHERE id = 1")
        .fetch_one(app.pool())
        .await
        .unwrap();
    assert_eq!(name, "SMP Nusantara 1");
    let (role, status): (String, String) =
        sqlx::query_as("SELECT role::text, status::text FROM users WHERE username = 'admin'")
            .fetch_one(app.pool())
            .await
            .unwrap();
    assert_eq!((role.as_str(), status.as_str()), ("super_admin", "active"));
    let audited: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE action = 'setup.completed'")
            .fetch_one(app.pool())
            .await
            .unwrap();
    assert_eq!(audited, 1);

    // Password tidak pernah disimpan mentah.
    let hash: String =
        sqlx::query_scalar("SELECT password_hash FROM users WHERE username = 'admin'")
            .fetch_one(app.pool())
            .await
            .unwrap();
    assert!(hash.starts_with("$argon2id$"));
}

#[tokio::test]
async fn second_setup_is_rejected_with_setup_already_done() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;

    let again = app
        .send(TestRequest::post("/api/v1/setup").json(valid_body()))
        .await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert_eq!(again.code(), Some("SETUP_ALREADY_DONE"));

    // Bahkan dengan token salah jawabannya tetap SETUP_ALREADY_DONE (FE → /login).
    let mut body = valid_body();
    body["setup_token"] = json!("salah");
    let again = app
        .send(TestRequest::post("/api/v1/setup").json(body))
        .await;
    assert_eq!(again.code(), Some("SETUP_ALREADY_DONE"));

    let admins: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE role = 'super_admin'")
        .fetch_one(app.pool())
        .await
        .unwrap();
    assert_eq!(admins, 1);
}

#[tokio::test]
async fn wrong_token_is_rejected_and_creates_nothing() {
    let app = TestApp::spawn().await;
    let mut body = valid_body();
    body["setup_token"] = json!("bukan-token");

    let res = app
        .send(TestRequest::post("/api/v1/setup").json(body))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(res.code(), Some("SETUP_TOKEN_INVALID"));
    assert_eq!(
        res.message(),
        Some("Kode setup tidak cocok. Lihat output install.sh di server.")
    );

    let users: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(app.pool())
        .await
        .unwrap();
    assert_eq!(users, 0);
    let status = app.send(TestRequest::get("/api/v1/setup/status")).await;
    assert_eq!(status.json.unwrap()["setup_done"], false);
}

#[tokio::test]
async fn missing_setup_token_env_blocks_setup() {
    let app = TestApp::spawn_without_setup_token().await;
    let res = app
        .send(TestRequest::post("/api/v1/setup").json(valid_body()))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(res.code(), Some("SETUP_TOKEN_INVALID"));
}

#[tokio::test]
async fn weak_password_is_rejected() {
    let app = TestApp::spawn().await;
    let mut body = valid_body();
    body["admin_password"] = json!("pendek7");

    let res = app
        .send(TestRequest::post("/api/v1/setup").json(body))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.code(), Some("WEAK_PASSWORD"));
    assert_eq!(res.message(), Some("Password minimal 8 karakter."));
}

#[tokio::test]
async fn invalid_fields_are_reported_per_field() {
    let app = TestApp::spawn().await;
    let mut body = valid_body();
    body["school_name"] = json!("   ");
    body["admin_username"] = json!("Admin Sekolah");

    let res = app
        .send(TestRequest::post("/api/v1/setup").json(body))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.code(), Some("VALIDATION_ERROR"));
    let fields = res.json.unwrap()["fields"].as_array().unwrap().clone();
    let names: Vec<&str> = fields
        .iter()
        .map(|f| f["field"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["school_name", "admin_username"]);
}

#[tokio::test]
async fn setup_requires_csrf_header() {
    let app = TestApp::spawn().await;
    let res = app
        .send(
            TestRequest::post("/api/v1/setup")
                .json(valid_body())
                .without_requested_with(),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(res.code(), Some("FORBIDDEN"));
}

#[tokio::test]
async fn database_refuses_a_second_super_admin() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;

    let err = sqlx::query(
        "INSERT INTO users (id, role, username, password_hash, full_name)
         VALUES ($1, 'super_admin', 'admin2', 'x', 'Kedua')",
    )
    .bind(uuid::Uuid::now_v7())
    .execute(app.pool())
    .await
    .unwrap_err();
    let db_err = err.as_database_error().expect("harus error database");
    assert_eq!(db_err.constraint(), Some("one_super_admin"));
}
