//! S16 demo scenario on the API (FR-88, FR-90): the super admin connects the
//! fake provider, activates and deactivates; `GET /teacher/rooms/{id}/ai-status`
//! follows on the next request. Also ownership, roles, quota, and the
//! monthly limit, and that the teacher never sees provider, model, or key.

use axum::{
    Router,
    http::{Method, StatusCode},
};
use boemi_domain::auth::Role;
use boemi_test_support::{
    AI_SECRET_KEY, DEFAULT_PASSWORD, TeacherFixture, TestApp, TestRequest, UserBuilder,
    assert_role_matrix,
    fake_ai::{FakeAi, router_with_ai},
    teacher_with_assignment,
};
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

const KEY: &str = "sk-test-PENANDA-RAHASIA-0123456789abcd";

struct Ctx {
    app: TestApp,
    router: Router,
    admin: String,
    teacher: TeacherFixture,
    room: Uuid,
}

async fn create_room(app: &TestApp, teacher: &TeacherFixture) -> Uuid {
    let res = app
        .send(
            TestRequest::post("/api/v1/teacher/rooms")
                .session(&teacher.cookie)
                .json(json!({
                    "title": "Ulangan AI", "subject_id": teacher.subject_id,
                    "duration_minutes": 30,
                })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    res.json.unwrap()["id"].as_str().unwrap().parse().unwrap()
}

impl Ctx {
    async fn new() -> Self {
        let app = TestApp::spawn().await;
        app.complete_setup().await;
        let fake = FakeAi::spawn().await;
        let (router, _) = router_with_ai(&app, &fake.url, Some(AI_SECRET_KEY));
        let admin = app.login("admin", DEFAULT_PASSWORD).await;
        let teacher = teacher_with_assignment(&app, "guru-ai").await;
        let room = create_room(&app, &teacher).await;
        Self {
            app,
            router,
            admin,
            teacher,
            room,
        }
    }

    async fn admin(&self, method: Method, path: &str, body: Option<Value>) -> Value {
        let mut req = TestRequest::new(method, &format!("/api/v1{path}")).session(&self.admin);
        if let Some(body) = body {
            req = req.json(body);
        }
        let res = self.app.send_via(self.router.clone(), req).await;
        assert_eq!(res.status, StatusCode::OK, "{path}: {:?}", res.json);
        res.json.unwrap()
    }

    async fn connect(&self) {
        self.admin(
            Method::POST,
            "/admin/ai/test",
            Some(json!({ "provider": "anthropic", "api_key": KEY })),
        )
        .await;
        self.save(json!({})).await;
    }

    async fn save(&self, patch: Value) {
        let mut body = json!({
            "provider": "anthropic", "model": "model-a", "api_key": KEY,
            "daily_limit": 5, "consent": true,
        });
        for (key, value) in patch.as_object().unwrap() {
            body[key] = value.clone();
        }
        self.admin(Method::PUT, "/admin/ai", Some(body)).await;
    }

    async fn status(&self) -> Value {
        let res = self
            .app
            .send_via(
                self.router.clone(),
                TestRequest::get(&format!("/api/v1/teacher/rooms/{}/ai-status", self.room))
                    .session(&self.teacher.cookie),
            )
            .await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
        res.json.unwrap()
    }

    async fn insert_generation(&self, status: &str, tokens: i64) {
        let today = OffsetDateTime::now_utc()
            .to_offset(self.app.config().report_utc_offset)
            .date();
        sqlx::query(
            "INSERT INTO ai_generations (id, teacher_id, room_id, provider, model, prompt_version,
                 status, input_tokens, counts_toward_quota, quota_day)
             VALUES ($1, $2, $3, 'anthropic', 'model-a', 'soal-pg-v1', $4, $5, $6, $7)",
        )
        .bind(Uuid::now_v7())
        .bind(self.teacher.teacher_id)
        .bind(self.room)
        .bind(status)
        .bind(tokens)
        .bind(status == "succeeded")
        .bind(today)
        .execute(self.app.pool())
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn demo_status_follows_connect_disable_enable_and_delete() {
    let ctx = Ctx::new().await;
    let status = ctx.status().await;
    assert_eq!(status["available"], false, "belum dikonfigurasi");
    assert_eq!(status["daily_limit"], 5);
    assert_eq!(status["remaining_today"], 5);
    assert_eq!(status["room_capacity_left"], 100);
    assert_eq!(status["active_generation_id"], Value::Null);
    // S18: the curriculum list is always offered (PRD AI 6.4).
    assert_eq!(status["subjects"].as_array().unwrap().len(), 20);
    assert_eq!(status["unavailable_reason"], "disabled");

    ctx.connect().await;
    assert_eq!(ctx.status().await["available"], true);

    ctx.admin(Method::POST, "/admin/ai/disable", None).await;
    assert_eq!(ctx.status().await["available"], false);

    ctx.admin(Method::POST, "/admin/ai/enable", None).await;
    assert_eq!(ctx.status().await["available"], true);

    ctx.admin(Method::DELETE, "/admin/ai", None).await;
    assert_eq!(ctx.status().await["available"], false);
}

#[tokio::test]
async fn teacher_never_sees_provider_model_or_key() {
    let ctx = Ctx::new().await;
    ctx.connect().await;
    let status = ctx.status().await;
    let mut fields: Vec<&str> = status
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        [
            "active_generation_id",
            "available",
            "daily_limit",
            "figures_available",
            "max_questions_per_request",
            "quota_resets_at",
            "remaining_today",
            "reviewable_generation_id",
            "room_capacity_left",
            "subjects",
            "suggested_grade",
            "suggested_subject",
        ]
    );
    let raw = status.to_string();
    for secret in ["PENANDA", "anthropic", "model-a", "sk-"] {
        assert!(!raw.contains(secret), "{secret} bocor ke guru: {raw}");
    }
}

#[tokio::test]
async fn remaining_quota_counts_only_successful_requests_today() {
    let ctx = Ctx::new().await;
    ctx.connect().await;
    ctx.insert_generation("succeeded", 100).await;
    ctx.insert_generation("succeeded", 100).await;
    ctx.insert_generation("failed", 100).await;
    ctx.insert_generation("blocked", 100).await;
    ctx.insert_generation("cancelled", 100).await;
    let status = ctx.status().await;
    assert_eq!(status["remaining_today"], 3);
    assert_eq!(status["available"], true);

    // Lowering the limit below today's usage leaves nothing (PRD AI 4.3).
    ctx.save(json!({ "api_key": null, "daily_limit": 1, "consent": null }))
        .await;
    let status = ctx.status().await;
    assert_eq!(status["daily_limit"], 1);
    assert_eq!(status["remaining_today"], 0);
}

#[tokio::test]
async fn running_request_is_reported() {
    let ctx = Ctx::new().await;
    ctx.connect().await;
    ctx.insert_generation("generating", 0).await;
    let status = ctx.status().await;
    assert!(status["active_generation_id"].is_string());
}

#[tokio::test]
async fn monthly_limit_reached_makes_the_feature_unavailable() {
    let ctx = Ctx::new().await;
    ctx.connect().await;
    ctx.save(json!({ "api_key": null, "monthly_token_limit": 1_000, "consent": null }))
        .await;
    ctx.insert_generation("succeeded", 999).await;
    assert_eq!(ctx.status().await["available"], true);
    ctx.insert_generation("failed", 1).await;
    assert_eq!(ctx.status().await["available"], false);
}

#[tokio::test]
async fn other_teachers_room_is_forbidden_and_missing_room_is_not_found() {
    let ctx = Ctx::new().await;
    let other = teacher_with_assignment(&ctx.app, "guru-lain").await;
    let get = |room: Uuid| {
        ctx.app.send_via(
            ctx.router.clone(),
            TestRequest::get(&format!("/api/v1/teacher/rooms/{room}/ai-status"))
                .session(&other.cookie),
        )
    };
    let res = get(ctx.room).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(res.code(), Some("FORBIDDEN"));
    let res = get(Uuid::now_v7()).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn only_teachers_reach_ai_status() {
    let app = TestApp::spawn().await;
    let path = format!("/api/v1/teacher/rooms/{}/ai-status", Uuid::now_v7());
    // A teacher gets 404 for the unknown room; every other role 403.
    for role in [Role::Student, Role::Proctor] {
        let username = format!("u-{}", role.as_str());
        UserBuilder::new(role)
            .username(&username)
            .insert(&app)
            .await;
        let cookie = app.login(&username, DEFAULT_PASSWORD).await;
        let res = app.send(TestRequest::get(&path).session(&cookie)).await;
        assert_eq!(res.status, StatusCode::FORBIDDEN, "{role:?}");
    }
    let res = app.send(TestRequest::get(&path)).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    // Keeps the shared helper in use for the admin side of the matrix.
    assert_role_matrix(
        &app,
        app.router(),
        Method::GET,
        "/api/v1/admin/ai",
        None,
        &[Role::SuperAdmin],
    )
    .await;
}
