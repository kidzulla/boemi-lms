//! `/admin/proctors` (S10, FR-54, ADR-15, `docs/TRD.md` 6.10): same rules as
//! teacher accounts (ADR-12), deactivation removes every session,
//! `active_proctors` in the summary.

use axum::http::{Method, StatusCode};
use boemi_domain::auth::Role;
use boemi_test_support::{DEFAULT_PASSWORD, TestApp, TestRequest, UserBuilder, assert_role_matrix};
use serde_json::json;
use uuid::Uuid;

async fn admin(app: &TestApp) -> String {
    app.complete_setup().await;
    app.login("admin", DEFAULT_PASSWORD).await
}

fn proctor_body(username: &str) -> serde_json::Value {
    json!({ "full_name": "Agus Wibowo", "username": username, "password": "awas-ujian-27" })
}

async fn create_proctor(app: &TestApp, cookie: &str, username: &str) -> Uuid {
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/proctors")
                .session(cookie)
                .json(proctor_body(username)),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    res.str("id").parse().unwrap()
}

async fn summary_active_proctors(app: &TestApp, cookie: &str) -> i64 {
    let res = app
        .send(TestRequest::get("/api/v1/admin/summary").session(cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    res.i64("active_proctors")
}

#[tokio::test]
async fn every_proctor_endpoint_is_super_admin_only() {
    let app = TestApp::spawn().await;
    // No setup: the matrix inserts its own super admin (ADR-11 allows one).
    let id = UserBuilder::new(Role::Proctor).insert(&app).await.id;
    let cases = [
        (Method::GET, "/api/v1/admin/proctors".to_owned(), None),
        (
            Method::POST,
            "/api/v1/admin/proctors".to_owned(),
            Some(proctor_body("matrix.baru")),
        ),
        (Method::GET, format!("/api/v1/admin/proctors/{id}"), None),
        (
            Method::PATCH,
            format!("/api/v1/admin/proctors/{id}"),
            Some(json!({ "full_name": "Nama Baru" })),
        ),
        (
            Method::POST,
            format!("/api/v1/admin/proctors/{id}/reset-password"),
            Some(json!({ "password": "sandi-baru-99" })),
        ),
        (
            Method::POST,
            format!("/api/v1/admin/proctors/{id}/activate"),
            None,
        ),
        (
            Method::POST,
            format!("/api/v1/admin/proctors/{id}/deactivate"),
            None,
        ),
    ];
    for (method, path, body) in cases {
        assert_role_matrix(&app, app.router(), method, &path, body, &[Role::SuperAdmin]).await;
    }
}

#[tokio::test]
async fn create_validates_like_teacher_accounts_and_proctor_can_login() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    assert_eq!(summary_active_proctors(&app, &cookie).await, 0);

    let res = app
        .send(
            TestRequest::post("/api/v1/admin/proctors")
                .session(&cookie)
                .json(json!({ "full_name": "", "username": "Agus W", "password": "pendek" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.code(), Some("VALIDATION_ERROR"));
    assert_eq!(res.field_message("full_name"), Some("Wajib diisi"));
    assert!(res.field_message("username").is_some());

    let mut body = proctor_body("agus.wibowo");
    body["password"] = json!("1234567");
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/proctors")
                .session(&cookie)
                .json(body),
        )
        .await;
    assert_eq!(res.code(), Some("WEAK_PASSWORD"));
    assert_eq!(res.message(), Some("Password minimal 8 karakter."));

    // Any 8-character password is accepted (ADR-12: no other checks).
    let mut body = proctor_body("agus.wibowo");
    body["password"] = json!("12345678");
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/proctors")
                .session(&cookie)
                .json(body),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let created = res.json.clone().unwrap();
    assert!(
        created.get("password").is_none() && created.get("password_hash").is_none(),
        "server tidak mengembalikan password"
    );
    assert_eq!(created["status"], "active");
    assert_eq!(created["full_name"], "Agus Wibowo");
    assert!(created["last_login_at"].is_null());

    // Username is unique across every role.
    UserBuilder::new(Role::Teacher)
        .username("guru.budi")
        .insert(&app)
        .await;
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/proctors")
                .session(&cookie)
                .json(proctor_body("guru.budi")),
        )
        .await;
    assert_eq!(res.code(), Some("VALIDATION_ERROR"));
    assert_eq!(
        res.field_message("username"),
        Some("Username sudah dipakai. Pilih username lain.")
    );

    let session = app.login("agus.wibowo", "12345678").await;
    let res = app
        .send(TestRequest::get("/api/v1/me").session(&session))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.str("role"), "proctor");
    assert_eq!(summary_active_proctors(&app, &cookie).await, 1);

    let res = app
        .send(TestRequest::get("/api/v1/admin/proctors").session(&cookie))
        .await;
    let item = &res.json.unwrap()["items"][0];
    assert!(item["last_login_at"].is_string(), "login terakhir tercatat");

    let actions: Vec<String> =
        sqlx::query_scalar("SELECT action FROM audit_logs WHERE action LIKE 'proctor.%'")
            .fetch_all(app.pool())
            .await
            .unwrap();
    assert_eq!(actions, ["proctor.created"]);
}

#[tokio::test]
async fn list_filters_by_status_and_search_and_only_returns_proctors() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    create_proctor(&app, &cookie, "agus.wibowo").await;
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/proctors")
                .session(&cookie)
                .json(json!({ "full_name": "Sri Wahyuni", "username": "sri.w", "password": "awas-ujian-27" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED);
    UserBuilder::new(Role::Proctor)
        .username("lama")
        .full_name("Pengawas Lama")
        .inactive()
        .insert(&app)
        .await;
    UserBuilder::new(Role::Teacher)
        .username("guru.agus")
        .full_name("Agus Guru")
        .insert(&app)
        .await;

    let res = app
        .send(TestRequest::get("/api/v1/admin/proctors").session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let body = res.json.unwrap();
    let names: Vec<&str> = body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["username"].as_str().unwrap())
        .collect();
    assert_eq!(names.len(), 2, "default aktif saja, tanpa guru: {names:?}");
    assert!(!names.contains(&"guru.agus"));
    assert_eq!(body["count_active"], 2);
    assert_eq!(body["count_inactive"], 1);
    assert_eq!(body["meta"]["total"], 2);

    let res = app
        .send(TestRequest::get("/api/v1/admin/proctors?status=inactive").session(&cookie))
        .await;
    let body = res.json.unwrap();
    assert_eq!(body["items"][0]["username"], "lama");
    assert_eq!(body["meta"]["total"], 1);

    let res = app
        .send(TestRequest::get("/api/v1/admin/proctors?q=agus&status=all").session(&cookie))
        .await;
    let body = res.json.unwrap();
    assert_eq!(body["meta"]["total"], 1);
    assert_eq!(body["items"][0]["username"], "agus.wibowo");
    assert_eq!(body["count_active"], 1, "jumlah per status ikut kata cari");
    assert_eq!(body["count_inactive"], 0);
}

#[tokio::test]
async fn update_detail_and_other_roles_are_not_found() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let id = create_proctor(&app, &cookie, "agus").await;
    let teacher = UserBuilder::new(Role::Teacher)
        .username("guru.lain")
        .insert(&app)
        .await;

    let res = app
        .send(
            TestRequest::patch(&format!("/api/v1/admin/proctors/{id}"))
                .session(&cookie)
                .json(json!({ "full_name": "  Agus Wibowo, S.E.  ", "username": "agus.w" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.str("full_name"), "Agus Wibowo, S.E.");
    assert_eq!(res.str("username"), "agus.w");

    let res = app
        .send(
            TestRequest::patch(&format!("/api/v1/admin/proctors/{id}"))
                .session(&cookie)
                .json(json!({ "username": "guru.lain" })),
        )
        .await;
    assert_eq!(
        res.field_message("username"),
        Some("Username sudah dipakai. Pilih username lain.")
    );

    let res = app
        .send(TestRequest::get(&format!("/api/v1/admin/proctors/{id}")).session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.str("username"), "agus.w");

    // A teacher id is not a proctor: every proctor endpoint answers 404 and
    // never touches the teacher (role is locked, ADR-15).
    for (method, path) in [
        (
            Method::GET,
            format!("/api/v1/admin/proctors/{}", teacher.id),
        ),
        (
            Method::POST,
            format!("/api/v1/admin/proctors/{}/deactivate", teacher.id),
        ),
        (
            Method::POST,
            format!("/api/v1/admin/proctors/{}/activate", teacher.id),
        ),
        (
            Method::GET,
            format!("/api/v1/admin/proctors/{}", Uuid::now_v7()),
        ),
    ] {
        let res = app
            .send(TestRequest::new(method, &path).session(&cookie))
            .await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(res.code(), Some("NOT_FOUND"));
    }
    let status: String = sqlx::query_scalar("SELECT status::text FROM users WHERE id = $1")
        .bind(teacher.id)
        .fetch_one(app.pool())
        .await
        .unwrap();
    assert_eq!(status, "active");
    // Teacher endpoints do not accept a proctor id either.
    let res = app
        .send(TestRequest::get(&format!("/api/v1/admin/teachers/{id}")).session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn reset_password_and_deactivate_remove_every_session() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let id = create_proctor(&app, &cookie, "agus").await;
    let router = app.router();
    let first = app.login("agus", "awas-ujian-27").await;
    let second = app.login("agus", "awas-ujian-27").await;

    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/admin/proctors/{id}/reset-password"))
                .session(&cookie)
                .json(json!({ "password": "short" })),
        )
        .await;
    assert_eq!(res.code(), Some("WEAK_PASSWORD"));
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/admin/proctors/{id}/reset-password"))
                .session(&cookie)
                .json(json!({ "password": "sandi-baru-99" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    for session in [&first, &second] {
        let res = app
            .send_via(
                router.clone(),
                TestRequest::get("/api/v1/me").session(session),
            )
            .await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED, "reset menghapus sesi");
    }
    let res = app
        .send(
            TestRequest::post("/api/v1/auth/login")
                .json(json!({ "username": "agus", "password": "awas-ujian-27" })),
        )
        .await;
    assert_eq!(
        res.status,
        StatusCode::UNAUTHORIZED,
        "password lama ditolak"
    );

    let a = app.login("agus", "sandi-baru-99").await;
    let b = app.login("agus", "sandi-baru-99").await;
    assert_eq!(summary_active_proctors(&app, &cookie).await, 1);

    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/admin/proctors/{id}/deactivate")).session(&cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.str("status"), "inactive");
    for session in [&a, &b] {
        let res = app
            .send_via(
                router.clone(),
                TestRequest::get("/api/v1/me").session(session),
            )
            .await;
        assert_eq!(
            res.status,
            StatusCode::UNAUTHORIZED,
            "nonaktifkan menghapus sesi"
        );
    }
    let sessions: i64 = sqlx::query_scalar("SELECT count(*) FROM sessions WHERE user_id = $1")
        .bind(id)
        .fetch_one(app.pool())
        .await
        .unwrap();
    assert_eq!(sessions, 0);
    let res = app
        .send(
            TestRequest::post("/api/v1/auth/login")
                .json(json!({ "username": "agus", "password": "sandi-baru-99" })),
        )
        .await;
    assert_eq!(
        res.status,
        StatusCode::FORBIDDEN,
        "akun nonaktif tidak bisa login"
    );
    assert_eq!(summary_active_proctors(&app, &cookie).await, 0);

    // Idempotent.
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/admin/proctors/{id}/deactivate")).session(&cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);

    let res = app
        .send(TestRequest::post(&format!("/api/v1/admin/proctors/{id}/activate")).session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.str("status"), "active");
    app.login("agus", "sandi-baru-99").await;
    assert_eq!(summary_active_proctors(&app, &cookie).await, 1);

    let actions: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM audit_logs WHERE action LIKE 'proctor.%' ORDER BY created_at, id",
    )
    .fetch_all(app.pool())
    .await
    .unwrap();
    assert_eq!(
        actions,
        [
            "proctor.created",
            "proctor.password_reset",
            "proctor.deactivated",
            "proctor.activated"
        ]
    );
}
