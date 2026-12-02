//! S9: `GET /admin/system` (ADR-09, `docs/TRD.md` 5): super admin only;
//! version, backup markers written by `backup.sh`, free disk, update status.

use axum::http::{Method, StatusCode};
use boemi_api::{AppState, build_router};
use boemi_domain::auth::Role;
use boemi_test_support::{DEFAULT_PASSWORD, TestApp, TestRequest, assert_role_matrix};

#[tokio::test]
async fn only_super_admin_reads_system_info() {
    let app = TestApp::spawn().await;
    assert_role_matrix(
        &app,
        app.router(),
        Method::GET,
        "/api/v1/admin/system",
        None,
        &[Role::SuperAdmin],
    )
    .await;
}

#[tokio::test]
async fn reports_version_backup_markers_and_disk() {
    let app = TestApp::spawn().await;
    let dir = app.config().backup_dir.clone();
    tokio::fs::create_dir_all(&dir).await.unwrap();
    tokio::fs::create_dir_all(&app.config().image_storage_dir)
        .await
        .unwrap();
    tokio::fs::write(dir.join("last-success"), "2026-11-17T18:00:03Z\n")
        .await
        .unwrap();
    tokio::fs::write(dir.join("last-failure"), "2026-11-18T18:00:05Z\n")
        .await
        .unwrap();
    let admin = app.complete_setup().await;
    let cookie = app.login(&admin, DEFAULT_PASSWORD).await;

    let res = app
        .send(TestRequest::get("/api/v1/admin/system").session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.unwrap();
    assert_eq!(body["app_version"], "test");
    assert_eq!(body["backup"]["readable"], true);
    assert_eq!(body["backup"]["last_success_at"], "2026-11-17T18:00:03Z");
    assert_eq!(body["backup"]["last_failure_at"], "2026-11-18T18:00:05Z");
    let disk = &body["disk"];
    assert!(disk["total_bytes"].as_u64().unwrap() > 0, "{disk}");
    assert!(disk["free_bytes"].as_u64().unwrap() <= disk["total_bytes"].as_u64().unwrap());
    assert!(disk["used_percent"].as_u64().unwrap() <= 100);
    // UPDATE_CHECK=false in the test config.
    assert_eq!(body["update"]["status"], "disabled");
    assert!(body["update"]["latest_version"].is_null());
    tokio::fs::remove_dir_all(&dir).await.ok();
}

#[tokio::test]
async fn missing_backup_dir_and_unset_release_source() {
    let app = TestApp::spawn().await;
    let mut config = app.config().clone();
    config.backup_dir = std::env::temp_dir().join("boemi-tidak-ada-backup-xyz");
    config.update_check = true;
    let state = AppState::new(app.pool().clone(), config).unwrap();
    let router = build_router(state);
    let admin = app.complete_setup().await;
    let res = app
        .send_via(
            router.clone(),
            TestRequest::post("/api/v1/auth/login").json(serde_json::json!({
                "username": admin, "password": DEFAULT_PASSWORD
            })),
        )
        .await;
    let cookie = res.session_cookie().unwrap();

    let res = app
        .send_via(
            router,
            TestRequest::get("/api/v1/admin/system").session(&cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.unwrap();
    assert_eq!(body["backup"]["readable"], false);
    assert!(body["backup"]["last_success_at"].is_null());
    assert_eq!(body["update"]["status"], "not_configured");
}

/// Serves `body` with `status` at `/latest.json`, counting hits and keeping
/// the last query string, like the vendor's release channel would.
async fn release_channel(
    status: u16,
    body: &'static str,
) -> (
    String,
    std::sync::Arc<std::sync::atomic::AtomicUsize>,
    std::sync::Arc<std::sync::Mutex<Option<String>>>,
) {
    use std::sync::{Arc, Mutex, atomic::AtomicUsize, atomic::Ordering};
    let hits = Arc::new(AtomicUsize::new(0));
    let query = Arc::new(Mutex::new(None));
    let (h, q) = (hits.clone(), query.clone());
    let router = axum::Router::new().route(
        "/latest.json",
        axum::routing::get(move |uri: axum::http::Uri| {
            let (h, q) = (h.clone(), q.clone());
            async move {
                h.fetch_add(1, Ordering::SeqCst);
                *q.lock().unwrap() = uri.query().map(str::to_owned);
                (
                    StatusCode::from_u16(status).unwrap(),
                    [("content-type", "application/json")],
                    body,
                )
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    (format!("http://{addr}/latest.json"), hits, query)
}

/// Router with the release check pointed at `url`, plus an admin session.
/// `app.complete_setup()` must have run (once) before.
async fn system_with_release_source(
    app: &TestApp,
    version: &str,
    url: String,
) -> (axum::Router, String) {
    let mut config = app.config().clone();
    config.app_version = version.to_owned();
    config.update_check = true;
    config.update_check_url = Some(url);
    let router = build_router(AppState::new(app.pool().clone(), config).unwrap());
    let res = app
        .send_via(
            router.clone(),
            TestRequest::post("/api/v1/auth/login").json(serde_json::json!({
                "username": "admin", "password": DEFAULT_PASSWORD
            })),
        )
        .await;
    (router, res.session_cookie().unwrap())
}

async fn update_of(app: &TestApp, router: &axum::Router, cookie: &str) -> serde_json::Value {
    let res = app
        .send_via(
            router.clone(),
            TestRequest::get("/api/v1/admin/system").session(cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    res.json.unwrap()["update"].clone()
}

#[tokio::test]
async fn newer_release_is_reported_and_cached() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let (url, hits, query) = release_channel(
        200,
        r#"{"latest_version":"1.2.0","release_url":"https://example.com/rilis/v1.2.0","released_at":"2026-11-18T00:00:00Z"}"#,
    )
    .await;
    let (router, cookie) = system_with_release_source(&app, "1.0.0", url).await;

    let update = update_of(&app, &router, &cookie).await;
    assert_eq!(update["status"], "available", "{update}");
    assert_eq!(update["latest_version"], "1.2.0");
    assert_eq!(update["release_url"], "https://example.com/rilis/v1.2.0");
    assert!(update["checked_at"].is_string());
    // Only the installed version leaves the server.
    assert_eq!(query.lock().unwrap().as_deref(), Some("current=1.0.0"));

    // Cached for 24 hours: the second page load does not call out again.
    let again = update_of(&app, &router, &cookie).await;
    assert_eq!(again, update);
    assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[tokio::test]
async fn same_release_is_up_to_date_and_unsafe_link_dropped() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let (url, _, _) = release_channel(
        200,
        r#"{"latest_version":"1.0.0","release_url":"javascript:alert(1)"}"#,
    )
    .await;
    let (router, cookie) = system_with_release_source(&app, "1.0.0", url).await;
    let update = update_of(&app, &router, &cookie).await;
    assert_eq!(update["status"], "up_to_date", "{update}");
    assert!(update["release_url"].is_null());
}

#[tokio::test]
async fn unreachable_or_broken_release_channel_fails_softly() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    for (status, body) in [
        (500, "{}"),
        (200, "bukan json"),
        (200, r#"{"latest_version":"x"}"#),
    ] {
        let (url, _, _) = release_channel(status, body).await;
        let (router, cookie) = system_with_release_source(&app, "1.0.0", url).await;
        let update = update_of(&app, &router, &cookie).await;
        assert_eq!(update["status"], "failed", "{status} {body}: {update}");
        assert!(update["latest_version"].is_null());
    }
    // Nothing listening on the port: connection refused, page still loads.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    let (router, cookie) =
        system_with_release_source(&app, "1.0.0", format!("http://{addr}/latest.json")).await;
    assert_eq!(update_of(&app, &router, &cookie).await["status"], "failed");
}
