//! `RequireRole<…>` extractor: every protected endpoint must reject the wrong
//! role with 403 and no session with 401. S1 has no role-specific business
//! endpoint yet, so the matrix runs against probe routes mounted on the real
//! router; later slices call `assert_role_matrix` on their own endpoints.

use axum::{
    Router,
    http::{Method, StatusCode},
    routing::get,
};
use boemi_api::auth::{CurrentUser, Monitor, Proctor, RequireRole, Student, SuperAdmin, Teacher};
use boemi_domain::auth::Role;
use boemi_test_support::{DEFAULT_PASSWORD, TestApp, TestRequest, assert_role_matrix};

async fn only_super_admin(user: RequireRole<SuperAdmin>) -> String {
    format!("ok {}", user.username)
}
async fn only_teacher(user: RequireRole<Teacher>) -> String {
    format!("ok {}", user.role)
}
async fn only_student(user: RequireRole<Student>) -> String {
    format!("ok {}", user.id)
}
async fn only_proctor(user: RequireRole<Proctor>) -> String {
    format!("ok {}", user.role)
}
async fn monitor(user: RequireRole<Monitor>) -> String {
    format!("ok {}", user.role)
}
async fn any_role(user: CurrentUser) -> String {
    format!("ok {}", user.user.username)
}

fn probe_router(app: &TestApp) -> Router {
    let probes = Router::new()
        .route("/probe/super-admin", get(only_super_admin))
        .route("/probe/teacher", get(only_teacher))
        .route("/probe/student", get(only_student))
        .route("/probe/proctor", get(only_proctor))
        .route("/probe/monitor", get(monitor))
        .route("/probe/any", get(any_role))
        .with_state(app.state().clone());
    app.router().nest("/api/v1", probes)
}

#[tokio::test]
async fn super_admin_route_rejects_other_roles() {
    let app = TestApp::spawn().await;
    assert_role_matrix(
        &app,
        probe_router(&app),
        Method::GET,
        "/api/v1/probe/super-admin",
        None,
        &[Role::SuperAdmin],
    )
    .await;
}

#[tokio::test]
async fn teacher_route_rejects_other_roles() {
    let app = TestApp::spawn().await;
    assert_role_matrix(
        &app,
        probe_router(&app),
        Method::GET,
        "/api/v1/probe/teacher",
        None,
        &[Role::Teacher],
    )
    .await;
}

#[tokio::test]
async fn student_route_rejects_other_roles() {
    let app = TestApp::spawn().await;
    assert_role_matrix(
        &app,
        probe_router(&app),
        Method::GET,
        "/api/v1/probe/student",
        None,
        &[Role::Student],
    )
    .await;
}

#[tokio::test]
async fn proctor_route_rejects_other_roles() {
    let app = TestApp::spawn().await;
    assert_role_matrix(
        &app,
        probe_router(&app),
        Method::GET,
        "/api/v1/probe/proctor",
        None,
        &[Role::Proctor],
    )
    .await;
}

/// ADR-15: monitoring accepts proctors and teachers, never super admins or
/// students.
#[tokio::test]
async fn monitor_route_accepts_proctor_and_teacher_only() {
    let app = TestApp::spawn().await;
    assert_role_matrix(
        &app,
        probe_router(&app),
        Method::GET,
        "/api/v1/probe/monitor",
        None,
        &[Role::Proctor, Role::Teacher],
    )
    .await;
}

#[tokio::test]
async fn current_user_route_allows_every_role_but_not_anonymous() {
    let app = TestApp::spawn().await;
    assert_role_matrix(
        &app,
        probe_router(&app),
        Method::GET,
        "/api/v1/probe/any",
        None,
        &Role::ALL,
    )
    .await;
}

#[tokio::test]
async fn me_is_available_to_every_role() {
    let app = TestApp::spawn().await;
    assert_role_matrix(
        &app,
        app.router(),
        Method::GET,
        "/api/v1/me",
        None,
        &Role::ALL,
    )
    .await;
}

#[tokio::test]
async fn inactive_user_session_is_rejected_by_extractor() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let cookie = app.login("admin", DEFAULT_PASSWORD).await;

    // Dinonaktifkan setelah login (S2 juga menghapus sesi; di sini hanya cache yang diuji).
    sqlx::query("UPDATE users SET status = 'inactive' WHERE username = 'admin'")
        .execute(app.pool())
        .await
        .unwrap();
    app.state()
        .sessions
        .remove(&boemi_infra::hash_token(&cookie))
        .await;
    let res = app
        .send_via(
            probe_router(&app),
            TestRequest::get("/api/v1/probe/super-admin").session(&cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
}
