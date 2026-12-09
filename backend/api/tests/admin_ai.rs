//! S16 (ADR-20, FR-75–FR-87): `/admin/ai*` against a fake provider server.
//! Covers the role matrix, the "tested with exactly these parameters" rule
//! (FR-80), consent (FR-82), every connection failure reason, the SSRF
//! guard, enable/disable/delete, audit rows, the rate limit, usage per
//! teacher, and the API key leak sweep (`docs/TRD.md` 7).

use std::time::Duration;

use axum::{
    Router,
    http::{Method, StatusCode},
};
use boemi_api::AppState;
use boemi_domain::auth::Role;
use boemi_test_support::{
    AI_SECRET_KEY, DEFAULT_PASSWORD, TestApp, TestRequest, TestResponse, assert_role_matrix,
    fake_ai::{DEFAULT_MODELS, FakeAi, Reply, dead_url, router_with_ai},
    teacher_with_assignment,
};
use serde_json::{Value, json};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

/// Appears nowhere but in requests to the provider.
const KEY: &str = "sk-test-PENANDA-RAHASIA-0123456789abcd";
const KEY_HINT: &str = "sk-…abcd";
const OTHER_KEY: &str = "sk-test-KUNCI-KEDUA-9876543210wxyz";
/// Stands in for provider error text that must never be forwarded.
const PROVIDER_TEXT: &str = "teks-galat-internal-penyedia";
const OTHER_SECRET: &str = "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=";

struct Ctx {
    app: TestApp,
    fake: FakeAi,
    router: Router,
    state: AppState,
    admin: String,
}

impl Ctx {
    async fn new() -> Self {
        let app = TestApp::spawn().await;
        app.complete_setup().await;
        let fake = FakeAi::spawn().await;
        let (router, state) = router_with_ai(&app, &fake.url, Some(AI_SECRET_KEY));
        let admin = app.login("admin", DEFAULT_PASSWORD).await;
        Self {
            app,
            fake,
            router,
            state,
            admin,
        }
    }

    async fn send(&self, method: Method, path: &str, body: Option<Value>) -> TestResponse {
        let mut req = TestRequest::new(method, &format!("/api/v1{path}")).session(&self.admin);
        if let Some(body) = body {
            req = req.json(body);
        }
        self.app.send_via(self.router.clone(), req).await
    }

    async fn config(&self) -> Value {
        let res = self.send(Method::GET, "/admin/ai", None).await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
        res.json.unwrap()
    }

    async fn test(&self, body: Value) -> TestResponse {
        self.send(Method::POST, "/admin/ai/test", Some(body)).await
    }

    async fn save(&self, body: Value) -> TestResponse {
        self.send(Method::PUT, "/admin/ai", Some(body)).await
    }

    /// Tests and saves an Anthropic configuration with `KEY` and `model-a`.
    async fn connect(&self) -> Value {
        let res = self
            .test(json!({ "provider": "anthropic", "api_key": KEY }))
            .await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
        let res = self.save(anthropic(Some(KEY), "model-a")).await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
        res.json.unwrap()
    }

    async fn audit_actions(&self) -> Vec<String> {
        sqlx::query_scalar(
            "SELECT action FROM audit_logs WHERE action LIKE 'ai.%' ORDER BY created_at, id",
        )
        .fetch_all(self.app.pool())
        .await
        .unwrap()
    }
}

fn anthropic(key: Option<&str>, model: &str) -> Value {
    json!({
        "provider": "anthropic", "model": model, "api_key": key,
        "daily_limit": 5, "consent": true,
    })
}

fn custom(key: Option<&str>, model: &str) -> Value {
    json!({
        "provider": "custom", "base_url": "https://ai.contoh.com/v1", "model": model,
        "api_key": key, "daily_limit": 5, "consent": true,
    })
}

fn reason(res: &TestResponse) -> Option<&str> {
    res.json.as_ref()?.get("reason")?.as_str()
}

// --- access ---------------------------------------------------------------

async fn matrix(paths: &[(Method, &str, Option<Value>)]) {
    let app = TestApp::spawn().await;
    for (method, path, body) in paths {
        assert_role_matrix(
            &app,
            app.router(),
            method.clone(),
            &format!("/api/v1{path}"),
            body.clone(),
            &[Role::SuperAdmin],
        )
        .await;
    }
}

#[tokio::test]
async fn only_super_admin_reads_config_and_usage() {
    matrix(&[
        (Method::GET, "/admin/ai", None),
        (Method::GET, "/admin/ai/usage", None),
    ])
    .await;
}

#[tokio::test]
async fn only_super_admin_tests_and_saves() {
    matrix(&[
        (
            Method::POST,
            "/admin/ai/test",
            Some(json!({ "provider": "anthropic" })),
        ),
        (Method::PUT, "/admin/ai", Some(anthropic(None, "model-a"))),
    ])
    .await;
}

#[tokio::test]
async fn only_super_admin_enables_disables_and_deletes() {
    matrix(&[
        (Method::POST, "/admin/ai/enable", None),
        (Method::POST, "/admin/ai/disable", None),
    ])
    .await;
    matrix(&[(Method::DELETE, "/admin/ai", None)]).await;
}

// --- configure --------------------------------------------------------------

#[tokio::test]
async fn starts_not_configured_with_default_limit() {
    let ctx = Ctx::new().await;
    let config = ctx.config().await;
    assert_eq!(config["status"], "not_configured");
    assert_eq!(config["secret_key_configured"], true);
    assert_eq!(config["daily_limit"], 5);
    assert_eq!(config["max_questions_per_request"], 30);
    assert_eq!(config["provider"], Value::Null);
    assert_eq!(config["api_key_hint"], Value::Null);
    assert_eq!(config["enabled"], false);
}

#[tokio::test]
async fn test_lists_models_then_first_save_activates() {
    let ctx = Ctx::new().await;
    let res = ctx
        .test(json!({ "provider": "anthropic", "api_key": KEY }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.unwrap();
    assert_eq!(body["ok"], true);
    assert_eq!(body["model_list_available"], true);
    assert_eq!(body["models"], json!(DEFAULT_MODELS));
    assert_eq!(body["model_verified"], false);
    // The key went to the provider, in the Anthropic header.
    let seen = ctx.fake.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].path, "/v1/models");
    assert_eq!(seen[0].api_key.as_deref(), Some(KEY));
    // Nothing is stored by a test.
    assert_eq!(ctx.config().await["status"], "not_configured");

    let res = ctx.save(anthropic(Some(KEY), "model-b")).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let config = res.json.unwrap();
    assert_eq!(config["status"], "active");
    assert_eq!(config["enabled"], true);
    assert_eq!(config["provider"], "anthropic");
    assert_eq!(config["model"], "model-b");
    assert_eq!(config["api_key_hint"], KEY_HINT);
    assert_eq!(config["key_readable"], true);
    assert_eq!(config["base_url"], Value::Null);
    assert_eq!(config["consented_by_name"], "Operator Sekolah");
    assert!(config["verified_at"].is_string());
    assert!(config["consented_at"].is_string());
    assert_eq!(config["price_currency"], "USD");
    assert_eq!(config["price_source"], "unknown");

    assert_eq!(
        ctx.audit_actions().await,
        ["ai.config_changed", "ai.consented", "ai.enabled"]
    );
}

#[tokio::test]
async fn save_requires_a_test_of_exactly_these_parameters() {
    let ctx = Ctx::new().await;
    // No test at all.
    let res = ctx.save(anthropic(Some(KEY), "model-a")).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("AI_NOT_VERIFIED"));
    assert_eq!(res.message(), Some("Uji koneksi dulu sebelum menyimpan."));

    let res = ctx
        .test(json!({ "provider": "anthropic", "api_key": KEY }))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    // Another key, one character off, another provider, a model the
    // provider did not list: each differs from what was tested.
    let one_off = format!("{}e", &KEY[..KEY.len() - 1]);
    for body in [
        anthropic(Some(OTHER_KEY), "model-a"),
        anthropic(Some(&one_off), "model-a"),
        json!({ "provider": "openai", "model": "model-a", "api_key": KEY, "daily_limit": 5, "consent": true }),
        anthropic(Some(KEY), "model-z"),
    ] {
        let res = ctx.save(body.clone()).await;
        assert_eq!(res.status, StatusCode::CONFLICT, "{body}");
        assert_eq!(res.code(), Some("AI_NOT_VERIFIED"), "{body}");
    }
    assert_eq!(ctx.config().await["status"], "not_configured");
    // The tested parameters themselves are accepted.
    let res = ctx.save(anthropic(Some(KEY), "model-a")).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
}

#[tokio::test]
async fn a_test_cannot_be_reused_after_the_configuration_is_saved() {
    let ctx = Ctx::new().await;
    ctx.connect().await;
    // The cached test was consumed by the save, and the stored fingerprint
    // only covers model-a, so switching to model-b needs a new test.
    let res = ctx.save(anthropic(None, "model-b")).await;
    assert_eq!(res.code(), Some("AI_NOT_VERIFIED"), "{:?}", res.json);
}

#[tokio::test]
async fn new_provider_needs_consent() {
    let ctx = Ctx::new().await;
    ctx.test(json!({ "provider": "anthropic", "api_key": KEY }))
        .await;
    for consent in [json!(false), Value::Null] {
        let mut body = anthropic(Some(KEY), "model-a");
        body["consent"] = consent;
        let res = ctx.save(body).await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            res.field_message("consent"),
            Some("Centang persetujuan ini untuk menyimpan.")
        );
    }
    assert_eq!(ctx.config().await["status"], "not_configured");
}

#[tokio::test]
async fn save_validates_every_field() {
    let ctx = Ctx::new().await;
    for (patch, field) in [
        (json!({ "daily_limit": 0 }), "daily_limit"),
        (json!({ "daily_limit": 51 }), "daily_limit"),
        (
            json!({ "max_questions_per_request": 0 }),
            "max_questions_per_request",
        ),
        (
            json!({ "max_questions_per_request": 51 }),
            "max_questions_per_request",
        ),
        (json!({ "model": "   " }), "model"),
        (json!({ "model": "m".repeat(201) }), "model"),
        (json!({ "monthly_token_limit": 0 }), "monthly_token_limit"),
    ] {
        let mut body = anthropic(Some(KEY), "model-a");
        for (key, value) in patch.as_object().unwrap() {
            body[key] = value.clone();
        }
        let res = ctx.save(body).await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{patch}");
        assert!(
            res.field_message(field).is_some(),
            "{patch}: {:?}",
            res.json
        );
    }
    let res = ctx
        .save(json!({ "provider": "anthropic", "model": "model-a", "daily_limit": 2.5 }))
        .await;
    assert!(res.status.is_client_error(), "bukan bilangan bulat ditolak");
    assert_eq!(ctx.fake.hits(), 0, "validasi tidak memanggil penyedia");
}

#[tokio::test]
async fn limits_change_without_a_new_test_and_prices_cannot_be_set() {
    let ctx = Ctx::new().await;
    ctx.connect().await;
    let before = ctx.fake.hits();
    let mut body = anthropic(None, "model-a");
    body["daily_limit"] = json!(12);
    body["monthly_token_limit"] = json!(2_000_000);
    // A price sent by an old client is ignored: the release table decides.
    body["price_input_per_mtok"] = json!(3.0);
    body["price_output_per_mtok"] = json!(15.0);
    body["consent"] = Value::Null;
    let res = ctx.save(body).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let config = res.json.unwrap();
    assert_eq!(config["daily_limit"], 12);
    assert_eq!(config["monthly_token_limit"], 2_000_000);
    assert_eq!(config["price_source"], "unknown");
    assert_eq!(config["effective_price_output_per_mtok"], Value::Null);
    assert!(config.get("price_input_per_mtok").is_none());
    assert_eq!(
        config["api_key_hint"], KEY_HINT,
        "key tersimpan tetap dipakai"
    );
    assert_eq!(config["status"], "active");
    assert_eq!(ctx.fake.hits(), before, "tidak ada panggilan ke penyedia");

    let payload: Value = sqlx::query_scalar(
        "SELECT payload FROM audit_logs WHERE action = 'ai.config_changed' ORDER BY created_at DESC, id DESC LIMIT 1",
    )
    .fetch_one(ctx.app.pool())
    .await
    .unwrap();
    assert_eq!(payload["daily_limit_before"], 5);
    assert_eq!(payload["daily_limit"], 12);
    assert_eq!(
        payload["changed"],
        json!(["daily_limit", "monthly_token_limit"])
    );
    assert!(payload.get("price_overridden").is_none());
}

#[tokio::test]
async fn question_limit_defaults_to_30_is_kept_when_omitted_and_is_audited() {
    let ctx = Ctx::new().await;
    ctx.connect().await;
    assert_eq!(ctx.config().await["max_questions_per_request"], 30);
    let before = ctx.fake.hits();

    let mut body = anthropic(None, "model-a");
    body["consent"] = Value::Null;
    body["max_questions_per_request"] = json!(50);
    let res = ctx.save(body).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.json.unwrap()["max_questions_per_request"], 50);
    assert_eq!(ctx.fake.hits(), before, "tidak ada panggilan ke penyedia");
    let payload: Value = sqlx::query_scalar(
        "SELECT payload FROM audit_logs WHERE action = 'ai.config_changed' ORDER BY created_at DESC, id DESC LIMIT 1",
    )
    .fetch_one(ctx.app.pool())
    .await
    .unwrap();
    assert_eq!(payload["changed"], json!(["max_questions_per_request"]));
    assert_eq!(payload["max_questions_per_request_before"], 30);
    assert_eq!(payload["max_questions_per_request"], 50);

    // A client that does not know the field keeps the stored value.
    let mut body = anthropic(None, "model-a");
    body["consent"] = Value::Null;
    body["daily_limit"] = json!(7);
    let res = ctx.save(body).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let config = res.json.unwrap();
    assert_eq!(config["daily_limit"], 7);
    assert_eq!(config["max_questions_per_request"], 50);
}

#[tokio::test]
async fn replacing_the_key_needs_a_new_test_and_is_audited() {
    let ctx = Ctx::new().await;
    ctx.connect().await;
    let res = ctx.save(anthropic(Some(OTHER_KEY), "model-a")).await;
    assert_eq!(res.code(), Some("AI_NOT_VERIFIED"));
    assert_eq!(ctx.config().await["api_key_hint"], KEY_HINT);

    let res = ctx
        .test(json!({ "provider": "anthropic", "api_key": OTHER_KEY }))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let res = ctx.save(anthropic(Some(OTHER_KEY), "model-a")).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.json.unwrap()["api_key_hint"], "sk-…wxyz");
    assert!(
        ctx.audit_actions()
            .await
            .contains(&"ai.key_replaced".to_owned())
    );
}

#[tokio::test]
async fn stored_key_is_reused_for_a_test_only_on_the_same_connection() {
    let ctx = Ctx::new().await;
    ctx.connect().await;
    let res = ctx.test(json!({ "provider": "anthropic" })).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(
        ctx.fake.seen().last().unwrap().api_key.as_deref(),
        Some(KEY)
    );
    // The stored Anthropic key is never sent to another provider.
    let before = ctx.fake.hits();
    let res = ctx.test(json!({ "provider": "openai" })).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.field_message("api_key"), Some("API key wajib diisi."));
    assert_eq!(ctx.fake.hits(), before);
}

#[tokio::test]
async fn changing_provider_replaces_config_and_asks_consent_again() {
    let ctx = Ctx::new().await;
    ctx.connect().await;
    ctx.send(Method::POST, "/admin/ai/disable", None).await;

    let res = ctx
        .test(json!({ "provider": "openai", "api_key": OTHER_KEY }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(ctx.fake.seen().last().unwrap().path, "/models");
    let mut body = json!({
        "provider": "openai", "model": "model-a", "api_key": OTHER_KEY, "daily_limit": 5,
    });
    let res = ctx.save(body.clone()).await;
    assert!(res.field_message("consent").is_some(), "{:?}", res.json);
    // Without a key the stored Anthropic key must not be carried over.
    let res = ctx
        .save(
            json!({ "provider": "openai", "model": "model-a", "daily_limit": 5, "consent": true }),
        )
        .await;
    assert_eq!(res.field_message("api_key"), Some("API key wajib diisi."));

    body["consent"] = json!(true);
    let res = ctx.save(body).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let config = res.json.unwrap();
    assert_eq!(config["provider"], "openai");
    assert_eq!(config["enabled"], true, "penyedia baru langsung aktif");
    let consents: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE action = 'ai.consented'")
            .fetch_one(ctx.app.pool())
            .await
            .unwrap();
    assert_eq!(consents, 2);
}

// --- Anthropic probe shape -------------------------------------------------

/// The connection test sends what a generate call sends, so a parameter the
/// model rejects (claude-fable-5-2: forced tool_choice, prefill, sampling,
/// explicit thinking) fails the test instead of the first teacher request.
#[tokio::test]
async fn anthropic_probe_uses_the_generate_request_shape() {
    let ctx = Ctx::new().await;
    let res = ctx
        .test(json!({ "provider": "anthropic", "api_key": KEY, "model": "claude-fable-5-2" }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.json.unwrap()["model_verified"], true);
    let probe = ctx.fake.seen().pop().unwrap();
    assert_eq!(probe.path, "/v1/messages");
    let body: Value = serde_json::from_str(&probe.body).unwrap();
    assert_eq!(body["model"], "claude-fable-5-2");
    for rejected in [
        "tool_choice",
        "tools",
        "temperature",
        "top_p",
        "top_k",
        "thinking",
    ] {
        assert!(body.get(rejected).is_none(), "{rejected} terkirim");
    }
    assert_eq!(body["messages"].as_array().unwrap().len(), 1);
    assert_eq!(body["messages"][0]["role"], "user");
    assert_eq!(body["output_config"]["format"]["type"], "json_schema");
    assert!(body["output_config"]["format"]["schema"]["properties"].is_object());
}

/// A model that refuses the request shape fails the test with a fixed
/// reason; a model that only lacks structured output is asked again without
/// it, exactly like a generate call.
#[tokio::test]
async fn anthropic_probe_falls_back_like_generate_and_fails_when_generate_would() {
    let ctx = Ctx::new().await;
    ctx.fake.push(Reply::error(
        400,
        "invalid_request_error",
        "output_config.format: not supported",
    ));
    let res = ctx
        .test(json!({ "provider": "anthropic", "api_key": KEY, "model": "model-a" }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let seen = ctx.fake.seen();
    let calls: Vec<Value> = seen
        .iter()
        .filter(|call| call.path == "/v1/messages")
        .map(|call| serde_json::from_str(&call.body).unwrap())
        .collect();
    assert_eq!(calls.len(), 2);
    assert!(calls[0].get("output_config").is_some());
    assert!(calls[1].get("output_config").is_none());

    // Every shape refused: the test fails, without the provider's text.
    ctx.fake.reset();
    ctx.fake.forget_seen();
    ctx.fake.set(|b| {
        b.messages = Reply::error(400, "invalid_request_error", PROVIDER_TEXT);
    });
    let res = ctx
        .test(json!({ "provider": "anthropic", "api_key": KEY, "model": "model-a" }))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.code(), Some("AI_CONNECTION_FAILED"));
    assert_eq!(reason(&res), Some("model_unsupported"));
    // Every rung was tried once: structured, forced tool, auto tool, prompt.
    let calls = ctx
        .fake
        .seen()
        .iter()
        .filter(|call| call.path == "/v1/messages")
        .count();
    assert_eq!(calls, 4);
    assert!(!res.json.unwrap().to_string().contains(PROVIDER_TEXT));
}

/// The temuan of 2026-12-09: the model was picked from the list, so the test
/// never probed it, and the first teacher request failed. Saving a changed
/// connection now proves a request shape first.
#[tokio::test]
async fn saving_a_listed_model_proves_a_request_shape_first() {
    let ctx = Ctx::new().await;
    let res = ctx
        .test(json!({ "provider": "anthropic", "api_key": KEY }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    // model-a is listed, but refuses every shape.
    ctx.fake.set(|b| b.refuse = vec!["messages"]);
    let res = ctx.save(anthropic(Some(KEY), "model-a")).await;
    assert_eq!(
        res.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{:?}",
        res.json
    );
    assert_eq!(res.code(), Some("AI_CONNECTION_FAILED"));
    assert_eq!(reason(&res), Some("model_unsupported"));
    assert_eq!(ctx.config().await["status"], "not_configured");

    // Only structured output refused: saved, with the shape that answered.
    ctx.fake.set(|b| b.refuse = vec!["output_config"]);
    let res = ctx.save(anthropic(Some(KEY), "model-a")).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let mode: Option<String> = sqlx::query_scalar("SELECT verified_mode FROM ai_config")
        .fetch_one(ctx.app.pool())
        .await
        .unwrap();
    assert_eq!(mode.as_deref(), Some("anthropic.forced_tool"));

    // Saving limits on the unchanged connection calls nobody and keeps it.
    ctx.fake.forget_seen();
    let mut limits = anthropic(None, "model-a");
    limits["daily_limit"] = json!(9);
    let res = ctx.save(limits).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(ctx.fake.hits(), 0);
    let mode: Option<String> = sqlx::query_scalar("SELECT verified_mode FROM ai_config")
        .fetch_one(ctx.app.pool())
        .await
        .unwrap();
    assert_eq!(mode.as_deref(), Some("anthropic.forced_tool"));
}

/// OpenAI-compatible endpoints get the same negotiation: a refused
/// `json_schema`, then a refused `max_tokens`, end on the shape that works.
#[tokio::test]
async fn openai_compatible_probe_negotiates_format_and_token_field() {
    let ctx = Ctx::new().await;
    ctx.fake.set(|b| {
        b.models = Reply::Html(404, "not found");
        b.refuse = vec!["json_schema", "\"max_tokens\""];
    });
    let res = ctx
        .test(json!({
            "provider": "custom", "base_url": "https://ai.contoh.com/v1",
            "api_key": KEY, "model": "model-sekolah",
        }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let bodies: Vec<Value> = ctx
        .fake
        .seen()
        .iter()
        .filter(|call| call.path == "/chat/completions")
        .map(|call| serde_json::from_str(&call.body).unwrap())
        .collect();
    let last = bodies.last().unwrap();
    assert_eq!(last["response_format"]["type"], "json_object");
    assert!(last.get("max_completion_tokens").is_some());
    assert!(last.get("max_tokens").is_none());
    for body in &bodies {
        for rejected in ["temperature", "top_p", "seed", "tools", "tool_choice"] {
            assert!(body.get(rejected).is_none(), "{rejected} terkirim");
        }
    }

    let res = ctx.save(custom(Some(KEY), "model-sekolah")).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let mode: Option<String> = sqlx::query_scalar("SELECT verified_mode FROM ai_config")
        .fetch_one(ctx.app.pool())
        .await
        .unwrap();
    assert_eq!(
        mode.as_deref(),
        Some("openai.json_object.max_completion_tokens")
    );
}

// --- custom endpoint and SSRF guard ---------------------------------------

#[tokio::test]
async fn custom_without_model_list_needs_a_typed_and_tested_model() {
    let ctx = Ctx::new().await;
    ctx.fake.set(|b| b.models = Reply::Html(404, "not found"));
    let res = ctx
        .test(json!({ "provider": "custom", "base_url": "https://ai.contoh.com/v1/", "api_key": KEY }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.unwrap();
    assert_eq!(body["model_list_available"], false);
    assert_eq!(body["models"], Value::Null);
    // The endpoint answered, but no model has been proven yet.
    let res = ctx.save(custom(Some(KEY), "model-sekolah")).await;
    assert_eq!(res.code(), Some("AI_NOT_VERIFIED"));

    let res = ctx
        .test(json!({
            "provider": "custom", "base_url": "https://ai.contoh.com/v1",
            "api_key": KEY, "model": "model-sekolah",
        }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.json.unwrap()["model_verified"], true);
    let probe = ctx.fake.seen().pop().unwrap();
    assert_eq!(probe.path, "/chat/completions");
    assert_eq!(probe.api_key.as_deref(), Some(KEY));
    assert!(probe.body.contains("model-sekolah"));

    let res = ctx.save(custom(Some(KEY), "model-sekolah")).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let config = res.json.unwrap();
    assert_eq!(config["base_url"], "https://ai.contoh.com/v1");
    // "model-sekolah" is not in the price table: tokens only.
    assert_eq!(config["price_source"], "unknown");
    assert_eq!(config["effective_price_input_per_mtok"], Value::Null);
    // Only the host of the endpoint reaches the audit log.
    let payload: Value =
        sqlx::query_scalar("SELECT payload FROM audit_logs WHERE action = 'ai.config_changed'")
            .fetch_one(ctx.app.pool())
            .await
            .unwrap();
    assert_eq!(payload["base_url_host"], "ai.contoh.com");
}

#[tokio::test]
async fn custom_endpoint_must_be_public_https() {
    let ctx = Ctx::new().await;
    for base_url in [
        "http://ai.contoh.com/v1",
        "https://localhost/v1",
        "https://127.0.0.1:8080/v1",
        "https://10.1.2.3/v1",
        "https://192.168.0.10/v1",
        "https://169.254.169.254/latest",
        "https://[::1]/v1",
        "https://user:pw@ai.contoh.com/v1",
        "ai.contoh.com",
    ] {
        let res = ctx
            .test(json!({ "provider": "custom", "base_url": base_url, "api_key": KEY }))
            .await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{base_url}");
        assert_eq!(res.code(), Some("AI_CONNECTION_FAILED"), "{base_url}");
        assert_eq!(reason(&res), Some("unreachable"), "{base_url}");
        let res = ctx
            .save(json!({
                "provider": "custom", "base_url": base_url, "model": "m",
                "api_key": KEY, "daily_limit": 5, "consent": true,
            }))
            .await;
        assert!(res.field_message("base_url").is_some(), "{base_url}");
    }
    let res = ctx
        .test(json!({ "provider": "custom", "api_key": KEY }))
        .await;
    assert_eq!(
        res.field_message("base_url"),
        Some("Alamat endpoint wajib diisi.")
    );
    assert_eq!(
        ctx.fake.hits(),
        0,
        "alamat terlarang tidak pernah dihubungi"
    );
}

// The resolver guard itself (a public name resolving to loopback) is covered
// without the network by `ai::net::tests::resolver_rejects_names_that_point_at_loopback`.

// --- failure reasons --------------------------------------------------------

/// Expected reason, how to arrange the fake, the test request, the message.
type FailureCase = (&'static str, Box<dyn Fn(&FakeAi)>, Value, &'static str);

#[tokio::test]
async fn provider_failures_map_to_fixed_reasons_and_never_leak_their_text() {
    let ctx = Ctx::new().await;
    let custom_test = json!({
        "provider": "custom", "base_url": "https://ai.contoh.com/v1",
        "api_key": KEY, "model": "model-x",
    });
    let cases: Vec<FailureCase> = vec![
        (
            "invalid_key",
            Box::new(|f| {
                f.set(|b| b.models = Reply::error(401, "authentication_error", PROVIDER_TEXT))
            }),
            json!({ "provider": "anthropic", "api_key": KEY }),
            "API key tidak diterima penyedia. Periksa lagi key-nya.",
        ),
        (
            "quota_exceeded",
            Box::new(|f| {
                f.set(|b| b.chat = Reply::error(429, "insufficient_quota", PROVIDER_TEXT))
            }),
            custom_test.clone(),
            "Saldo atau kuota di akun penyedia AI habis. Isi ulang di situs penyedia.",
        ),
        (
            "not_openai_compatible",
            Box::new(|f| f.set(|b| b.models = Reply::Html(200, "<html>halo</html>"))),
            json!({ "provider": "custom", "base_url": "https://ai.contoh.com/v1", "api_key": KEY }),
            "Endpoint ini tidak memakai format yang kompatibel dengan OpenAI.",
        ),
        (
            "model_not_found",
            Box::new(|f| {
                f.set(|b| b.messages = Reply::error(404, "not_found_error", PROVIDER_TEXT))
            }),
            json!({ "provider": "anthropic", "api_key": KEY, "model": "model-hilang" }),
            "Model tidak ditemukan di penyedia ini. Periksa nama modelnya.",
        ),
        (
            "unreachable",
            Box::new(|f| f.set(|b| b.models = Reply::error(503, "api_error", PROVIDER_TEXT))),
            json!({ "provider": "openai", "api_key": KEY }),
            "Endpoint tidak bisa dihubungi. Periksa alamatnya dan koneksi internet server.",
        ),
        (
            "timeout",
            Box::new(|f| f.set(|b| b.delay = Duration::from_secs(4))),
            json!({ "provider": "anthropic", "api_key": KEY }),
            "Penyedia AI tidak menjawab dalam 15 detik. Coba lagi sebentar lagi.",
        ),
    ];
    for (expected, arrange, body, message) in cases {
        ctx.fake.reset();
        arrange(&ctx.fake);
        let res = ctx.test(body).await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{expected}");
        assert_eq!(res.code(), Some("AI_CONNECTION_FAILED"), "{expected}");
        assert_eq!(reason(&res), Some(expected));
        assert_eq!(res.message(), Some(message));
        let raw = res.json.unwrap().to_string();
        assert!(!raw.contains(PROVIDER_TEXT), "{expected}: {raw}");
        assert!(!raw.contains(KEY), "{expected}: {raw}");
    }
    // A failed test verifies nothing.
    ctx.fake.reset();
    let res = ctx.save(anthropic(Some(KEY), "model-a")).await;
    assert_eq!(res.code(), Some("AI_NOT_VERIFIED"));
}

#[tokio::test]
async fn dead_provider_is_unreachable() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let (router, _) = router_with_ai(&app, &dead_url(), Some(AI_SECRET_KEY));
    let admin = app.login("admin", DEFAULT_PASSWORD).await;
    let res = app
        .send_via(
            router,
            TestRequest::post("/api/v1/admin/ai/test")
                .session(&admin)
                .json(json!({ "provider": "anthropic", "api_key": KEY })),
        )
        .await;
    assert_eq!(res.code(), Some("AI_CONNECTION_FAILED"));
    assert_eq!(reason(&res), Some("unreachable"));
}

#[tokio::test]
async fn connection_test_is_rate_limited_per_super_admin() {
    let ctx = Ctx::new().await;
    for i in 0..10 {
        let res = ctx
            .test(json!({ "provider": "anthropic", "api_key": KEY }))
            .await;
        assert_eq!(res.status, StatusCode::OK, "uji ke-{}", i + 1);
    }
    let res = ctx
        .test(json!({ "provider": "anthropic", "api_key": KEY }))
        .await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(res.code(), Some("RATE_LIMITED"));
    assert_eq!(ctx.fake.hits(), 10, "uji ke-11 tidak memanggil penyedia");
}

// --- enable, disable, delete -----------------------------------------------

#[tokio::test]
async fn disable_enable_and_delete() {
    let ctx = Ctx::new().await;
    for path in ["/admin/ai/enable", "/admin/ai/disable"] {
        let res = ctx.send(Method::POST, path, None).await;
        assert_eq!(res.status, StatusCode::CONFLICT, "{path}");
        assert_eq!(res.code(), Some("AI_NOT_VERIFIED"));
    }
    ctx.connect().await;

    let res = ctx.send(Method::POST, "/admin/ai/disable", None).await;
    assert_eq!(res.status, StatusCode::OK);
    let config = res.json.unwrap();
    assert_eq!(config["status"], "inactive");
    assert_eq!(config["model"], "model-a", "konfigurasi tetap tersimpan");
    // Idempotent: a second disable changes and audits nothing.
    ctx.send(Method::POST, "/admin/ai/disable", None).await;

    let res = ctx.send(Method::POST, "/admin/ai/enable", None).await;
    assert_eq!(res.json.unwrap()["status"], "active");

    let res = ctx.send(Method::DELETE, "/admin/ai", None).await;
    assert_eq!(res.status, StatusCode::OK);
    let config = res.json.unwrap();
    assert_eq!(config["status"], "not_configured");
    assert_eq!(config["api_key_hint"], Value::Null);
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM ai_config")
        .fetch_one(ctx.app.pool())
        .await
        .unwrap();
    assert_eq!(rows, 0);
    // Deleting again is harmless.
    let res = ctx.send(Method::DELETE, "/admin/ai", None).await;
    assert_eq!(res.status, StatusCode::OK);

    assert_eq!(
        ctx.audit_actions().await,
        [
            "ai.config_changed",
            "ai.consented",
            "ai.enabled",
            "ai.disabled",
            "ai.enabled",
            "ai.config_deleted",
        ]
    );
}

// --- AI_SECRET_KEY ----------------------------------------------------------

#[tokio::test]
async fn empty_secret_key_blocks_test_and_save_but_not_the_page() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let fake = FakeAi::spawn().await;
    let (router, _) = router_with_ai(&app, &fake.url, None);
    let admin = app.login("admin", DEFAULT_PASSWORD).await;
    let send = |req: TestRequest| app.send_via(router.clone(), req.session(&admin));

    let res = send(TestRequest::get("/api/v1/admin/ai")).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json.unwrap()["secret_key_configured"], false);
    for req in [
        TestRequest::post("/api/v1/admin/ai/test")
            .json(json!({ "provider": "anthropic", "api_key": KEY })),
        TestRequest::put("/api/v1/admin/ai").json(anthropic(Some(KEY), "model-a")),
    ] {
        let res = send(req).await;
        assert_eq!(res.status, StatusCode::CONFLICT);
        assert_eq!(res.code(), Some("AI_SECRET_KEY_MISSING"));
    }
    assert_eq!(fake.hits(), 0);
}

#[tokio::test]
async fn restore_with_another_secret_makes_the_key_unreadable_not_a_500() {
    let ctx = Ctx::new().await;
    ctx.connect().await;
    // Same database, another server secret (restore onto a new server).
    let (router, _) = router_with_ai(&ctx.app, &ctx.fake.url, Some(OTHER_SECRET));
    let send = |req: TestRequest| ctx.app.send_via(router.clone(), req.session(&ctx.admin));

    let res = send(TestRequest::get("/api/v1/admin/ai")).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let config = res.json.unwrap();
    assert_eq!(config["status"], "problem");
    assert_eq!(config["key_readable"], false);
    assert_eq!(config["api_key_hint"], KEY_HINT);

    let res = send(TestRequest::put("/api/v1/admin/ai").json(anthropic(None, "model-a"))).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("api_key"),
        Some("API key tidak bisa dibaca di server ini. Isi ulang key, lalu uji koneksi.")
    );
    // Re-entering the key after a test brings the feature back.
    let res = send(
        TestRequest::post("/api/v1/admin/ai/test")
            .json(json!({ "provider": "anthropic", "api_key": KEY })),
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let res =
        send(TestRequest::put("/api/v1/admin/ai").json(anthropic(Some(KEY), "model-a"))).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.json.unwrap()["status"], "active");
}

#[tokio::test]
async fn a_recorded_provider_error_is_a_problem_until_the_connection_tests_ok() {
    let ctx = Ctx::new().await;
    ctx.connect().await;
    // S18 records permanent provider failures like this.
    sqlx::query(
        "UPDATE ai_config SET last_error_code = 'invalid_key',
             last_error_at = verified_at + interval '1 millisecond'",
    )
    .execute(ctx.app.pool())
    .await
    .unwrap();
    let config = ctx.config().await;
    assert_eq!(config["status"], "problem");
    assert_eq!(config["last_error_code"], "invalid_key");

    let res = ctx.test(json!({ "provider": "anthropic" })).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let config = ctx.config().await;
    assert_eq!(config["status"], "active");
    assert_eq!(
        config["last_error_code"],
        Value::Null,
        "galat lama dibersihkan"
    );
}

#[tokio::test]
async fn saving_limits_never_hides_an_error_recorded_after_the_last_test() {
    let ctx = Ctx::new().await;
    ctx.connect().await;
    // A test of the stored connection is cached for ten minutes...
    let res = ctx.test(json!({ "provider": "anthropic" })).await;
    assert_eq!(res.status, StatusCode::OK);
    let verified_before = ctx.config().await["verified_at"].clone();
    // ...then the provider starts failing (recorded by S18)...
    sqlx::query(
        "UPDATE ai_config SET last_error_code = 'quota_exceeded',
             last_error_at = verified_at + interval '1 millisecond'",
    )
    .execute(ctx.app.pool())
    .await
    .unwrap();
    // ...and the admin only changes a limit. The cached test must not be
    // applied: the feature stays "problem" and `verified_at` does not move.
    let mut body = anthropic(None, "model-a");
    body["daily_limit"] = json!(9);
    let res = ctx.save(body).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let config = res.json.unwrap();
    assert_eq!(config["daily_limit"], 9);
    assert_eq!(config["status"], "problem");
    assert_eq!(config["last_error_code"], "quota_exceeded");
    assert_eq!(config["verified_at"], verified_before);
}

#[tokio::test]
async fn stored_key_is_never_reused_for_another_custom_endpoint() {
    let ctx = Ctx::new().await;
    let probe = json!({
        "provider": "custom", "base_url": "https://ai.contoh.com/v1",
        "api_key": KEY, "model": "model-sekolah",
    });
    assert_eq!(ctx.test(probe).await.status, StatusCode::OK);
    assert_eq!(
        ctx.save(custom(Some(KEY), "model-sekolah")).await.status,
        StatusCode::OK
    );
    let before = ctx.fake.hits();
    // Same provider, another endpoint, no key typed: the key must be asked
    // for, both when testing and when saving.
    let mut moved = custom(None, "model-sekolah");
    moved["base_url"] = json!("https://lain.contoh.com/v1");
    moved["consent"] = Value::Null;
    let res = ctx.save(moved).await;
    assert_eq!(
        res.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{:?}",
        res.json
    );
    assert_eq!(res.field_message("api_key"), Some("API key wajib diisi."));
    let res = ctx
        .test(json!({ "provider": "custom", "base_url": "https://lain.contoh.com/v1" }))
        .await;
    assert_eq!(res.field_message("api_key"), Some("API key wajib diisi."));
    assert_eq!(
        ctx.fake.hits(),
        before,
        "key tersimpan tidak dikirim ke endpoint lain"
    );
    assert_eq!(ctx.config().await["base_url"], "https://ai.contoh.com/v1");
}

// --- leak sweep ---------------------------------------------------------------

#[tokio::test]
async fn api_key_never_appears_in_responses_audit_or_plain_columns() {
    let ctx = Ctx::new().await;
    let teacher = teacher_with_assignment(&ctx.app, "guru-ai").await;
    let mut bodies: Vec<String> = Vec::new();
    let mut keep = |res: TestResponse| {
        bodies.push(res.json.map(|v| v.to_string()).unwrap_or_default());
    };

    keep(
        ctx.test(json!({ "provider": "anthropic", "api_key": KEY }))
            .await,
    );
    keep(ctx.save(anthropic(Some(KEY), "model-a")).await);
    keep(ctx.send(Method::GET, "/admin/ai", None).await);
    keep(ctx.send(Method::GET, "/admin/ai/usage", None).await);
    keep(ctx.send(Method::POST, "/admin/ai/disable", None).await);
    keep(ctx.send(Method::POST, "/admin/ai/enable", None).await);
    // Failures and validation errors echo nothing either.
    ctx.fake
        .set(|b| b.models = Reply::error(401, "authentication_error", KEY));
    keep(
        ctx.test(json!({ "provider": "anthropic", "api_key": KEY }))
            .await,
    );
    keep(ctx.save(anthropic(Some(KEY), "")).await);
    keep(ctx.save(anthropic(Some(KEY), "model-z")).await);
    // Teacher endpoints.
    for path in ["/api/v1/teacher/rooms", "/api/v1/me"] {
        let res = ctx
            .app
            .send_via(
                ctx.router.clone(),
                TestRequest::get(path).session(&teacher.cookie),
            )
            .await;
        keep(res);
    }
    keep(ctx.send(Method::DELETE, "/admin/ai", None).await);
    assert!(bodies.iter().all(|b| !b.is_empty()));
    for body in &bodies {
        assert!(!body.contains(KEY), "key bocor di respons: {body}");
        assert!(!body.contains("PENANDA"), "potongan key bocor: {body}");
    }

    let audit: Vec<String> = sqlx::query_scalar("SELECT payload::text FROM audit_logs")
        .fetch_all(ctx.app.pool())
        .await
        .unwrap();
    assert!(audit.len() >= 6);
    for payload in &audit {
        assert!(
            !payload.contains("PENANDA"),
            "key bocor di audit: {payload}"
        );
    }

    // At rest: only ciphertext and the masked hint.
    ctx.fake.reset();
    ctx.connect().await;
    let (hint, ciphertext, as_text): (String, Vec<u8>, String) = sqlx::query_as(
        "SELECT api_key_hint, api_key_ciphertext, (to_jsonb(c) - 'api_key_ciphertext')::text FROM ai_config c",
    )
    .fetch_one(ctx.app.pool())
    .await
    .unwrap();
    assert_eq!(hint, KEY_HINT);
    assert!(!as_text.contains("PENANDA"), "{as_text}");
    assert!(!ciphertext.windows(7).any(|w| w == b"PENANDA"));
    assert!(ciphertext.len() > KEY.len(), "nonce + tag ikut tersimpan");
    // The state itself never formats the key.
    assert!(!format!("{:?}", ctx.state.config.ai_base_url_override).contains("PENANDA"));
}

// --- usage ------------------------------------------------------------------

struct Gen<'a> {
    teacher: Uuid,
    room: Uuid,
    day: Date,
    status: &'a str,
    produced: i32,
    tokens: (i64, i64),
    cost: Option<(f64, &'a str)>,
}

async fn insert_generation(app: &TestApp, g: Gen<'_>) {
    sqlx::query(
        "INSERT INTO ai_generations (id, teacher_id, room_id, provider, model, prompt_version,
             status, produced_count, input_tokens, output_tokens, cost_estimate, cost_currency,
             counts_toward_quota, quota_day)
         VALUES ($1, $2, $3, 'anthropic', 'model-a', 'soal-pg-v1', $4, $5, $6, $7, $8, $9, $10, $11)",
    )
    .bind(Uuid::now_v7())
    .bind(g.teacher)
    .bind(g.room)
    .bind(g.status)
    .bind(g.produced)
    .bind(g.tokens.0)
    .bind(g.tokens.1)
    .bind(g.cost.map(|c| c.0))
    .bind(g.cost.map(|c| c.1))
    .bind(g.status == "succeeded")
    .bind(g.day)
    .execute(app.pool())
    .await
    .unwrap();
}

async fn room_of(app: &TestApp, cookie: &str, subject_id: Uuid) -> Uuid {
    let res = app
        .send(
            TestRequest::post("/api/v1/teacher/rooms")
                .session(cookie)
                .json(json!({
                    "title": "Ulangan AI", "subject_id": subject_id, "duration_minutes": 30,
                })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    res.json.unwrap()["id"].as_str().unwrap().parse().unwrap()
}

fn today(ctx: &Ctx) -> Date {
    OffsetDateTime::now_utc()
        .to_offset(ctx.state.config.report_utc_offset)
        .date()
}

#[tokio::test]
async fn usage_is_empty_before_any_request() {
    let ctx = Ctx::new().await;
    let res = ctx
        .send(Method::GET, "/admin/ai/usage?period=today", None)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.unwrap();
    assert_eq!(body["period"], "today");
    assert_eq!(body["items"], json!([]));
    assert_eq!(body["teachers"], 0);
    assert_eq!(body["totals"]["cost_usd"], Value::Null);
    assert_eq!(body["month_tokens_used"], 0);
    assert_eq!(body["monthly_level"], "ok");
    assert_eq!(body["from"], body["to"]);
    let res = ctx
        .send(Method::GET, "/admin/ai/usage?period=tahun", None)
        .await;
    assert!(res.status.is_client_error());
}

#[tokio::test]
async fn usage_totals_per_teacher_period_and_currency() {
    let ctx = Ctx::new().await;
    let ani = teacher_with_assignment(&ctx.app, "ani").await;
    let budi = teacher_with_assignment(&ctx.app, "budi").await;
    sqlx::query("UPDATE users SET full_name = username WHERE role = 'teacher'")
        .execute(ctx.app.pool())
        .await
        .unwrap();
    let room_a = room_of(&ctx.app, &ani.cookie, ani.subject_id).await;
    let room_b = room_of(&ctx.app, &budi.cookie, budi.subject_id).await;
    let today = today(&ctx);
    let days_ago = |n: i64| today - time::Duration::days(n);
    let gen_of = |teacher, room, day, status, produced, tokens, cost| Gen {
        teacher,
        room,
        day,
        status,
        produced,
        tokens,
        cost,
    };
    for g in [
        gen_of(
            ani.teacher_id,
            room_a,
            today,
            "succeeded",
            10,
            (1_000, 2_000),
            Some((0.5, "USD")),
        ),
        gen_of(ani.teacher_id, room_a, today, "failed", 0, (400, 0), None),
        gen_of(
            ani.teacher_id,
            room_a,
            days_ago(3),
            "blocked",
            0,
            (300, 50),
            Some((0.1, "USD")),
        ),
        gen_of(
            ani.teacher_id,
            room_a,
            days_ago(20),
            "succeeded",
            5,
            (2_000, 3_000),
            Some((1.0, "USD")),
        ),
        gen_of(
            budi.teacher_id,
            room_b,
            today,
            "succeeded",
            8,
            (5_000, 5_000),
            Some((12_000.0, "IDR")),
        ),
        gen_of(
            budi.teacher_id,
            room_b,
            days_ago(3),
            "cancelled",
            0,
            (10, 0),
            None,
        ),
        // Outside every period.
        gen_of(
            budi.teacher_id,
            room_b,
            days_ago(45),
            "succeeded",
            30,
            (9_000, 9_000),
            Some((9.0, "USD")),
        ),
    ] {
        insert_generation(&ctx.app, g).await;
    }

    let c = &ctx;
    let usage = |period: &'static str| async move {
        let res = c
            .send(
                Method::GET,
                &format!("/admin/ai/usage?period={period}"),
                None,
            )
            .await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
        res.json.unwrap()
    };

    let day = usage("today").await;
    assert_eq!(day["teachers"], 2);
    assert_eq!(day["totals"]["succeeded"], 2);
    assert_eq!(day["totals"]["failed"], 1);
    assert_eq!(day["totals"]["blocked"], 0);
    assert_eq!(day["totals"]["questions"], 18);
    assert_eq!(day["totals"]["input_tokens"], 6_400);
    assert_eq!(day["totals"]["output_tokens"], 7_000);
    // Currencies are reported side by side, never summed.
    assert_eq!(day["totals"]["cost_usd"], 0.5);
    assert_eq!(day["totals"]["cost_idr"], 12_000.0);
    // Highest USD cost first; a Rupiah-only row has no USD cost.
    assert_eq!(day["items"][0]["full_name"], "ani");
    assert_eq!(day["items"][0]["cost_usd"], 0.5);
    assert_eq!(day["items"][0]["cost_idr"], Value::Null);
    assert_eq!(day["items"][1]["cost_idr"], 12_000.0);
    assert_eq!(day["items"][1]["teacher_id"], budi.teacher_id.to_string());

    let week = usage("7d").await;
    assert_eq!(week["totals"]["blocked"], 1);
    assert_eq!(week["totals"]["succeeded"], 2);
    assert!((week["totals"]["cost_usd"].as_f64().unwrap() - 0.6).abs() < 1e-9);

    let month30 = usage("30d").await;
    assert_eq!(month30["totals"]["succeeded"], 3);
    assert_eq!(month30["totals"]["questions"], 23);
    assert!((month30["totals"]["cost_usd"].as_f64().unwrap() - 1.6).abs() < 1e-9);
    assert_eq!(month30["from"].as_str().unwrap().len(), 10);

    // Default period is 30 days.
    let res = ctx.send(Method::GET, "/admin/ai/usage", None).await;
    assert_eq!(res.json.unwrap()["period"], "30d");
}

#[tokio::test]
async fn monthly_token_limit_warns_at_80_percent_and_reports_reached() {
    let ctx = Ctx::new().await;
    ctx.connect().await;
    let ani = teacher_with_assignment(&ctx.app, "ani").await;
    let room = room_of(&ctx.app, &ani.cookie, ani.subject_id).await;
    let today = today(&ctx);
    let set_limit = |limit: Value| async {
        let mut body = anthropic(None, "model-a");
        body["monthly_token_limit"] = limit;
        let res = ctx.save(body).await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    };
    let level = || async {
        let body = ctx
            .send(Method::GET, "/admin/ai/usage?period=month", None)
            .await
            .json
            .unwrap();
        (
            body["monthly_level"].as_str().unwrap().to_owned(),
            body["monthly_percent"].clone(),
            body["month_tokens_used"].as_i64().unwrap(),
        )
    };
    insert_generation(
        &ctx.app,
        Gen {
            teacher: ani.teacher_id,
            room,
            day: today,
            status: "succeeded",
            produced: 5,
            tokens: (500, 300),
            cost: None,
        },
    )
    .await;

    assert_eq!(level().await, ("ok".to_owned(), Value::Null, 800));
    set_limit(json!(10_000)).await;
    assert_eq!(level().await, ("ok".to_owned(), json!(8), 800));
    set_limit(json!(1_000)).await;
    assert_eq!(level().await, ("warning".to_owned(), json!(80), 800));
    set_limit(json!(800)).await;
    assert_eq!(level().await, ("reached".to_owned(), json!(100), 800));
    // Failed requests still spend tokens.
    insert_generation(
        &ctx.app,
        Gen {
            teacher: ani.teacher_id,
            room,
            day: today,
            status: "failed",
            produced: 0,
            tokens: (200, 0),
            cost: None,
        },
    )
    .await;
    assert_eq!(level().await, ("reached".to_owned(), json!(125), 1_000));
}

// --- findings of the security review ---------------------------------------

#[tokio::test]
async fn custom_model_list_alone_never_verifies_a_model() {
    // A Custom endpoint may list models without checking the key, so only a
    // probed model can be saved, even when it appears in the list.
    let ctx = Ctx::new().await;
    let res = ctx
        .test(
            json!({ "provider": "custom", "base_url": "https://ai.contoh.com/v1", "api_key": KEY }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.json.unwrap()["models"], json!(DEFAULT_MODELS));
    let res = ctx.save(custom(Some(KEY), "model-a")).await;
    assert_eq!(res.code(), Some("AI_NOT_VERIFIED"), "{:?}", res.json);

    let res = ctx
        .test(json!({
            "provider": "custom", "base_url": "https://ai.contoh.com/v1",
            "api_key": KEY, "model": "model-a",
        }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let res = ctx.save(custom(Some(KEY), "model-a")).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
}

#[tokio::test]
async fn oversized_or_malformed_keys_are_rejected_before_any_call() {
    let ctx = Ctx::new().await;
    let long = "k".repeat(513);
    for bad in [
        long.as_str(),
        "sk-ada spasi-di-tengah-0123456789",
        "sk-baris\nbaru-0123456789abcdef",
    ] {
        let res = ctx
            .test(json!({ "provider": "anthropic", "api_key": bad }))
            .await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            res.field_message("api_key"),
            Some("API key tidak valid. Periksa lagi key-nya.")
        );
        let res = ctx.save(anthropic(Some(bad), "model-a")).await;
        assert!(res.field_message("api_key").is_some(), "{:?}", res.json);
        assert!(!res.json.unwrap().to_string().contains(bad));
    }
    assert_eq!(ctx.fake.hits(), 0);
}

#[tokio::test]
async fn concurrent_first_saves_leave_one_consistent_configuration() {
    let ctx = Ctx::new().await;
    ctx.test(json!({ "provider": "anthropic", "api_key": KEY }))
        .await;
    let (a, b) = tokio::join!(
        ctx.save(anthropic(Some(KEY), "model-a")),
        ctx.save(anthropic(Some(KEY), "model-b")),
    );
    // The second save runs after the first consumed the cached test: it is
    // either an ordinary rejection or (when it won the lock) the accepted one.
    let ok = [&a, &b]
        .iter()
        .filter(|r| r.status == StatusCode::OK)
        .count();
    assert_eq!(ok, 1, "{:?} / {:?}", a.json, b.json);
    let consents: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE action = 'ai.consented'")
            .fetch_one(ctx.app.pool())
            .await
            .unwrap();
    assert_eq!(consents, 1, "persetujuan tercatat tepat sekali");
}
