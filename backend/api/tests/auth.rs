//! Login, logout, `/me`, lockout, CSRF, rate limit (`docs/TRD.md` 7).

use axum::http::StatusCode;
use boemi_domain::auth::Role;
use boemi_test_support::{DEFAULT_PASSWORD, TestApp, TestRequest, UserBuilder};
use serde_json::json;

fn login_body(username: &str, password: &str) -> serde_json::Value {
    json!({ "username": username, "password": password })
}

#[tokio::test]
async fn login_sets_session_cookie_and_me_works() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;

    let res = app
        .send(TestRequest::post("/api/v1/auth/login").json(login_body("admin", DEFAULT_PASSWORD)))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let cookie_header = res.set_cookie().expect("Set-Cookie tidak ada");
    assert!(cookie_header.contains("HttpOnly"), "{cookie_header}");
    assert!(cookie_header.contains("SameSite=Lax"), "{cookie_header}");
    assert!(cookie_header.contains("Path=/"), "{cookie_header}");
    assert!(
        !cookie_header.contains("Secure"),
        "COOKIE_SECURE=false di tes"
    );
    let body = res.json.clone().unwrap();
    assert_eq!(body["role"], "super_admin");
    assert_eq!(body["username"], "admin");
    assert_eq!(body["school"]["name"], "SMP Nusantara 1");

    let cookie = res.session_cookie().unwrap();
    let me = app
        .send(TestRequest::get("/api/v1/me").session(&cookie))
        .await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.json.unwrap()["full_name"], "Operator Sekolah");

    let last_login: Option<time::OffsetDateTime> =
        sqlx::query_scalar("SELECT last_login_at FROM users WHERE username = 'admin'")
            .fetch_one(app.pool())
            .await
            .unwrap();
    assert!(last_login.is_some());
    let sessions: i64 = sqlx::query_scalar("SELECT count(*) FROM sessions")
        .fetch_one(app.pool())
        .await
        .unwrap();
    assert_eq!(sessions, 1);
    let token_stored_raw: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM sessions WHERE encode(token_hash, 'escape') = $1)",
    )
    .bind(&cookie)
    .fetch_one(app.pool())
    .await
    .unwrap();
    assert!(!token_stored_raw, "token mentah tidak boleh tersimpan");
}

#[tokio::test]
async fn username_is_case_insensitive_and_trimmed() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let res = app
        .send(
            TestRequest::post("/api/v1/auth/login").json(login_body("  ADMIN ", DEFAULT_PASSWORD)),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
}

#[tokio::test]
async fn wrong_password_and_unknown_user_look_identical() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;

    let wrong = app
        .send(TestRequest::post("/api/v1/auth/login").json(login_body("admin", "salah-sekali")))
        .await;
    let unknown = app
        .send(TestRequest::post("/api/v1/auth/login").json(login_body("tidak-ada", "salah-sekali")))
        .await;
    for res in [&wrong, &unknown] {
        assert_eq!(res.status, StatusCode::UNAUTHORIZED);
        assert_eq!(res.code(), Some("UNAUTHENTICATED"));
        assert_eq!(res.message(), Some("Username atau password salah"));
        assert!(res.set_cookie().is_none());
    }
}

#[tokio::test]
async fn empty_fields_are_validation_errors() {
    let app = TestApp::spawn().await;
    let res = app
        .send(TestRequest::post("/api/v1/auth/login").json(login_body("", "")))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.code(), Some("VALIDATION_ERROR"));
}

#[tokio::test]
async fn ten_failures_lock_the_account_for_fifteen_minutes() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;

    for i in 1..=10 {
        // IP berbeda tiap kali supaya yang diuji kunci akun, bukan limit IP.
        let res = app
            .send(
                TestRequest::post("/api/v1/auth/login")
                    .json(login_body("admin", "salah"))
                    .from_ip(&format!("198.51.100.{i}")),
            )
            .await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED, "gagal ke-{i}");
    }

    // Percobaan ke-11 dengan password BENAR tetap ditolak selama terkunci.
    let res = app
        .send(
            TestRequest::post("/api/v1/auth/login")
                .json(login_body("admin", DEFAULT_PASSWORD))
                .from_ip("198.51.100.11"),
        )
        .await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(res.code(), Some("RATE_LIMITED"));
    assert_eq!(
        res.message(),
        Some("Terlalu banyak percobaan gagal. Coba lagi dalam 15 menit.")
    );

    let (count, locked_until): (i32, Option<time::OffsetDateTime>) = sqlx::query_as(
        "SELECT failed_login_count, locked_until FROM users WHERE username = 'admin'",
    )
    .fetch_one(app.pool())
    .await
    .unwrap();
    assert_eq!(count, 10);
    let until = locked_until.expect("locked_until harus terisi");
    let remaining = until - time::OffsetDateTime::now_utc();
    assert!(remaining > time::Duration::minutes(14) && remaining <= time::Duration::minutes(15));
    let locked_audit: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE action = 'auth.locked'")
            .fetch_one(app.pool())
            .await
            .unwrap();
    assert_eq!(locked_audit, 1);

    // Setelah kunci lewat (disimulasikan), login benar bekerja dan counter reset.
    sqlx::query(
        "UPDATE users SET locked_until = now() - interval '1 second' WHERE username = 'admin'",
    )
    .execute(app.pool())
    .await
    .unwrap();
    let res = app
        .send(
            TestRequest::post("/api/v1/auth/login")
                .json(login_body("admin", DEFAULT_PASSWORD))
                .from_ip("198.51.100.12"),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let count: i32 =
        sqlx::query_scalar("SELECT failed_login_count FROM users WHERE username = 'admin'")
            .fetch_one(app.pool())
            .await
            .unwrap();
    assert_eq!(count, 0);
}

#[tokio::test]
async fn inactive_account_cannot_login() {
    let app = TestApp::spawn().await;
    UserBuilder::new(Role::Teacher)
        .username("guru.nonaktif")
        .inactive()
        .insert(&app)
        .await;

    let res = app
        .send(
            TestRequest::post("/api/v1/auth/login")
                .json(login_body("guru.nonaktif", DEFAULT_PASSWORD)),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(res.code(), Some("FORBIDDEN"));
    assert_eq!(
        res.message(),
        Some("Akun ini sudah dinonaktifkan. Hubungi super admin sekolah.")
    );
    assert!(res.set_cookie().is_none());

    // Password salah pada akun nonaktif tidak membocorkan status akun.
    let res = app
        .send(
            TestRequest::post("/api/v1/auth/login")
                .json(login_body("guru.nonaktif", "salah-sekali")),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn logout_removes_session_and_is_idempotent() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let cookie = app.login("admin", DEFAULT_PASSWORD).await;

    let res = app
        .send(TestRequest::post("/api/v1/auth/logout").session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let cleared = res.set_cookie().expect("cookie harus dikosongkan");
    assert!(cleared.contains("Max-Age=0"), "{cleared}");

    let me = app
        .send(TestRequest::get("/api/v1/me").session(&cookie))
        .await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
    assert_eq!(me.code(), Some("UNAUTHENTICATED"));

    let sessions: i64 = sqlx::query_scalar("SELECT count(*) FROM sessions")
        .fetch_one(app.pool())
        .await
        .unwrap();
    assert_eq!(sessions, 0);

    // Tanpa sesi pun tetap 204.
    let again = app.send(TestRequest::post("/api/v1/auth/logout")).await;
    assert_eq!(again.status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn me_without_session_or_with_garbage_cookie_is_unauthenticated() {
    let app = TestApp::spawn().await;
    let res = app.send(TestRequest::get("/api/v1/me")).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    let res = app
        .send(TestRequest::get("/api/v1/me").session("bukan-token"))
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn expired_session_is_rejected_and_active_one_is_extended() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let cookie = app.login("admin", DEFAULT_PASSWORD).await;

    // Sisa < setengah TTL → diperpanjang saat dipakai.
    sqlx::query("UPDATE sessions SET expires_at = now() + interval '1 hour'")
        .execute(app.pool())
        .await
        .unwrap();
    // Cache 60 detik masih menyimpan expires_at lama; paksa baca ulang.
    app.state()
        .sessions
        .remove(&boemi_infra::hash_token(&cookie))
        .await;
    let me = app
        .send(TestRequest::get("/api/v1/me").session(&cookie))
        .await;
    assert_eq!(me.status, StatusCode::OK);
    let remaining: f64 =
        sqlx::query_scalar("SELECT EXTRACT(EPOCH FROM (expires_at - now()))::float8 FROM sessions")
            .fetch_one(app.pool())
            .await
            .unwrap();
    assert!(
        remaining > 11.0 * 3600.0,
        "sesi harus digeser ke ~12 jam, sisa {remaining}s"
    );

    // Kedaluwarsa → 401.
    sqlx::query("UPDATE sessions SET expires_at = now() - interval '1 second'")
        .execute(app.pool())
        .await
        .unwrap();
    app.state()
        .sessions
        .remove(&boemi_infra::hash_token(&cookie))
        .await;
    let me = app
        .send(TestRequest::get("/api/v1/me").session(&cookie))
        .await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn login_requires_csrf_header() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let res = app
        .send(
            TestRequest::post("/api/v1/auth/login")
                .json(login_body("admin", DEFAULT_PASSWORD))
                .without_requested_with(),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(res.code(), Some("FORBIDDEN"));
}

/// S9 (keputusan user): tanpa batas per IP secara bawaan, karena satu kelas
/// login dari satu IP NAT sekolah. Kunci akun tetap berlaku (tes di atas).
#[tokio::test]
async fn login_has_no_per_ip_limit_by_default() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    assert_eq!(app.config().login_rate_limit_per_minute, 0);
    let router = app.router();
    // 30 siswa satu kelas dari satu IP: tidak ada 429 selain kunci akun.
    for i in 1..=30 {
        let res = app
            .send_via(
                router.clone(),
                TestRequest::post("/api/v1/auth/login")
                    .json(login_body(&format!("siswa-{i}"), "x"))
                    .from_ip("192.0.2.77"),
            )
            .await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED, "request ke-{i}");
    }
    let res = app
        .send_via(
            router,
            TestRequest::post("/api/v1/auth/login")
                .json(login_body("admin", DEFAULT_PASSWORD))
                .from_ip("192.0.2.77"),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
}

#[tokio::test]
async fn login_is_rate_limited_per_ip_when_enabled() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let mut config = app.config().clone();
    config.login_rate_limit_per_minute = 10;
    let router =
        boemi_api::build_router(boemi_api::AppState::new(app.pool().clone(), config).unwrap());

    for i in 1..=10 {
        let res = app
            .send_via(
                router.clone(),
                TestRequest::post("/api/v1/auth/login")
                    .json(login_body("tidak-ada", "x"))
                    .from_ip("192.0.2.77"),
            )
            .await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED, "request ke-{i}");
    }
    let res = app
        .send_via(
            router.clone(),
            TestRequest::post("/api/v1/auth/login")
                .json(login_body("tidak-ada", "x"))
                .from_ip("192.0.2.77"),
        )
        .await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(res.code(), Some("RATE_LIMITED"));

    // IP lain tidak terpengaruh.
    let res = app
        .send_via(
            router,
            TestRequest::post("/api/v1/auth/login")
                .json(login_body("admin", DEFAULT_PASSWORD))
                .from_ip("192.0.2.78"),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
}

#[tokio::test]
async fn student_me_includes_class_and_teacher_me_does_not() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let class_id = uuid::Uuid::now_v7();
    sqlx::query("INSERT INTO classes (id, name, academic_year) VALUES ($1, '7A', '2026/2027')")
        .bind(class_id)
        .execute(app.pool())
        .await
        .unwrap();
    UserBuilder::new(Role::Student)
        .nisn("0012345678")
        .class_id(class_id)
        .insert(&app)
        .await;
    UserBuilder::new(Role::Teacher).insert(&app).await;

    let cookie = app.login("siswa", DEFAULT_PASSWORD).await;
    let me = app
        .send(TestRequest::get("/api/v1/me").session(&cookie))
        .await;
    let body = me.json.unwrap();
    assert_eq!(body["role"], "student");
    assert_eq!(body["class_id"], class_id.to_string());

    let cookie = app.login("guru", DEFAULT_PASSWORD).await;
    let me = app
        .send(TestRequest::get("/api/v1/me").session(&cookie))
        .await;
    let body = me.json.unwrap();
    assert_eq!(body["role"], "teacher");
    assert!(body["class_id"].is_null());
}
