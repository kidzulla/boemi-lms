//! `boemi-admin reset-superadmin` (ADR-08, ADR-11): recovers the single
//! super admin without the web UI.

use axum::http::StatusCode;
use boemi_api::admin_cli::{ResetError, reset_superadmin};
use boemi_test_support::{DEFAULT_PASSWORD, TestApp, TestRequest};
use serde_json::json;

#[tokio::test]
async fn reset_changes_password_and_revokes_sessions() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let old_cookie = app.login("admin", DEFAULT_PASSWORD).await;

    let outcome = reset_superadmin(app.pool(), &app.state().hasher, None, "password-baru-123")
        .await
        .unwrap();
    assert_eq!(outcome.username, "admin");
    assert_eq!(outcome.sessions_removed, 1);

    // Sesi lama mati (cache dilewati karena proses CLI terpisah; di tes dibersihkan manual).
    app.state()
        .sessions
        .remove(&boemi_infra::hash_token(&old_cookie))
        .await;
    let me = app
        .send(TestRequest::get("/api/v1/me").session(&old_cookie))
        .await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);

    // Password lama tidak berlaku, password baru berlaku.
    let old = app
        .send(
            TestRequest::post("/api/v1/auth/login")
                .json(json!({"username": "admin", "password": DEFAULT_PASSWORD})),
        )
        .await;
    assert_eq!(old.status, StatusCode::UNAUTHORIZED);
    app.login("admin", "password-baru-123").await;

    let audited: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_logs WHERE action = 'superadmin.password_reset'",
    )
    .fetch_one(app.pool())
    .await
    .unwrap();
    assert_eq!(audited, 1);
}

#[tokio::test]
async fn reset_can_rename_and_clears_lockout() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    sqlx::query(
        "UPDATE users SET failed_login_count = 10, locked_until = now() + interval '15 minutes'",
    )
    .execute(app.pool())
    .await
    .unwrap();

    let outcome = reset_superadmin(
        app.pool(),
        &app.state().hasher,
        Some("kepala.lab"),
        "password-baru-123",
    )
    .await
    .unwrap();
    assert_eq!(outcome.username, "kepala.lab");
    app.login("kepala.lab", "password-baru-123").await;
}

#[tokio::test]
async fn reset_rejects_weak_password_bad_username_and_missing_admin() {
    let app = TestApp::spawn().await;

    let err = reset_superadmin(app.pool(), &app.state().hasher, None, "pendek")
        .await
        .unwrap_err();
    assert!(matches!(err, ResetError::WeakPassword(_)), "{err}");

    let err = reset_superadmin(
        app.pool(),
        &app.state().hasher,
        Some("Nama Besar"),
        "password-baru-123",
    )
    .await
    .unwrap_err();
    assert!(matches!(err, ResetError::InvalidUsername(_)), "{err}");

    let err = reset_superadmin(app.pool(), &app.state().hasher, None, "password-baru-123")
        .await
        .unwrap_err();
    assert!(matches!(err, ResetError::NoSuperAdmin), "{err}");
    assert_eq!(
        err.to_string(),
        "belum ada super admin; jalankan wizard /setup lebih dulu"
    );
}
