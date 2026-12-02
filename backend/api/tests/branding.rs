//! `GET /public/branding` minimal S1 version (ADR-10).

use axum::http::StatusCode;
use boemi_test_support::{TestApp, TestRequest};

#[tokio::test]
async fn branding_is_neutral_before_setup_and_named_after() {
    let app = TestApp::spawn().await;

    let before = app.send(TestRequest::get("/api/v1/public/branding")).await;
    assert_eq!(before.status, StatusCode::OK);
    let body = before.json.unwrap();
    assert_eq!(body["name"], "");
    assert_eq!(body["primary_color"], "#1f55d1");
    assert!(body["logo_url"].is_null());
    assert_eq!(body["app_version"], "test");

    app.complete_setup().await;
    let after = app.send(TestRequest::get("/api/v1/public/branding")).await;
    let body = after.json.unwrap();
    assert_eq!(body["name"], "SMP Nusantara 1");
    assert_eq!(body["primary_color"], "#1f55d1");
}
