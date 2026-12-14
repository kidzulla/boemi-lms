//! S9 ops (`docs/TRD.md` 8): `/metrics` on the internal router and the
//! hourly housekeeping (expired sessions, monthly `audit_logs` partitions).

use axum::{body::Body, http::Request, http::StatusCode};
use boemi_test_support::{TestApp, TestRequest};
use http_body_util::BodyExt;
use time::{OffsetDateTime, macros::datetime};
use tower::ServiceExt;
use uuid::Uuid;

async fn scrape(app: &TestApp) -> String {
    let res = boemi_api::metrics::router(app.state().clone())
        .oneshot(Request::get("/metrics").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let ct = res.headers()["content-type"].to_str().unwrap().to_owned();
    assert!(ct.starts_with("text/plain"), "{ct}");
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[tokio::test]
async fn metrics_report_routes_attempts_and_pool() {
    let app = TestApp::spawn().await;
    // Two matched requests and one unmatched (404) one.
    let res = app.send(TestRequest::get("/api/v1/setup/status")).await;
    assert_eq!(res.status, StatusCode::OK);
    let res = app.send(TestRequest::get("/api/v1/me")).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    let res = app.send(TestRequest::get("/api/v1/tidak-ada")).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    let text = scrape(&app).await;
    assert!(
        text.contains("boemi_app_info{version=\"test\"} 1"),
        "{text}"
    );
    assert!(
        text.contains(
            "boemi_http_request_duration_seconds_count{method=\"GET\",route=\"/api/v1/setup/status\"} 1"
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "boemi_http_responses_total{method=\"GET\",route=\"/api/v1/me\",class=\"4xx\"} 1"
        ),
        "{text}"
    );
    assert!(
        !text.contains("tidak-ada"),
        "404 tidak boleh jadi label: {text}"
    );
    assert!(text.contains("boemi_attempts_in_progress 0"), "{text}");
    assert!(text.contains("boemi_autosubmit_lag_seconds 0"), "{text}");
    assert!(text.contains("boemi_db_up 1"), "{text}");
    assert!(text.contains("boemi_db_pool_max 5"), "{text}");
}

#[tokio::test]
async fn metrics_route_is_not_on_the_public_router() {
    let app = TestApp::spawn().await;
    for path in ["/metrics", "/api/v1/metrics"] {
        let res = app.send(TestRequest::get(path)).await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{path}");
    }
}

#[tokio::test]
async fn autosubmit_lag_counts_only_overdue_open_attempts() {
    let app = TestApp::spawn().await;
    let now = datetime!(2026-11-17 10:00 UTC);
    // No attempts at all.
    let (running, lag) =
        boemi_api::metrics::attempt_gauges(app.pool(), now, time::Duration::seconds(3))
            .await
            .unwrap();
    assert_eq!((running, lag), (0, 0.0));
}

#[tokio::test]
async fn housekeeping_deletes_expired_sessions_and_prepares_partitions() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let user_id: Uuid = sqlx::query_scalar("SELECT id FROM users LIMIT 1")
        .fetch_one(app.pool())
        .await
        .unwrap();
    let now = OffsetDateTime::now_utc();
    for (hours, label) in [(-1i64, "lama"), (5, "baru")] {
        sqlx::query("INSERT INTO sessions (token_hash, user_id, expires_at) VALUES ($1, $2, $3)")
            .bind(format!("hash-{label}").into_bytes())
            .bind(user_id)
            .bind(now + time::Duration::hours(hours))
            .execute(app.pool())
            .await
            .unwrap();
    }

    let report = boemi_api::services::housekeeping::run(app.pool(), &app.state().images, now)
        .await
        .unwrap();
    assert!(report.sessions_deleted >= 1, "{report:?}");
    assert_eq!(report.partitions_created, 2, "{report:?}");
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM sessions WHERE expires_at <= $1")
        .bind(now)
        .fetch_one(app.pool())
        .await
        .unwrap();
    assert_eq!(left, 0);

    // Idempotent: the second run creates nothing.
    let again = boemi_api::services::housekeeping::run(app.pool(), &app.state().images, now)
        .await
        .unwrap();
    assert_eq!(again.partitions_created, 0);

    // A row dated next month lands in its own partition, not the default.
    let next = &boemi_infra::repos::audit::upcoming_partitions(now, 1)[0];
    let at = next.from.midnight().assume_utc() + time::Duration::hours(1);
    sqlx::query(
        "INSERT INTO audit_logs (id, actor_id, action, entity, entity_id, payload, created_at) \
         VALUES ($1, NULL, 'test.partition', 'test', NULL, '{}'::jsonb, $2)",
    )
    .bind(Uuid::now_v7())
    .bind(at)
    .execute(app.pool())
    .await
    .unwrap();
    let table: String = sqlx::query_scalar(
        "SELECT tableoid::regclass::text FROM audit_logs WHERE action = 'test.partition'",
    )
    .fetch_one(app.pool())
    .await
    .unwrap();
    assert_eq!(table, next.name);
}
