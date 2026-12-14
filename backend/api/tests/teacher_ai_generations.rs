//! S18 on the API with the fake provider (`docs/TRD.md` 6.14, bagian 14):
//! register → poll → save, the retry table, quota that only shrinks on
//! success, one running request per teacher, ownership, the limits, restart
//! recovery, and draft expiry. No test here calls a paid API.

use std::time::Duration;

use axum::{
    Router,
    http::{Method, StatusCode},
};
use boemi_domain::{
    ai::generation::{GENERATE_MAX_TOKENS_CAP, RELEVANCE_MAX_TOKENS, generate_max_tokens},
    auth::Role,
};
use boemi_test_support::{
    AI_SECRET_KEY, DEFAULT_PASSWORD, TeacherFixture, TestApp, TestRequest, TestResponse,
    UserBuilder,
    fake_ai::{FakeAi, Reply, router_with_ai_config},
    seed_class, seed_subject, teacher_with_assignment,
};
use serde_json::{Value, json};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

const KEY: &str = "sk-test-PENANDA-RAHASIA-0123456789abcd";
const PROVIDER_SECRET_TEXT: &str = "PESAN-RAHASIA-DARI-PROVIDER";
const TOPIC: &str = "Sistem persamaan linear dua variabel";

struct Ctx {
    app: TestApp,
    router: Router,
    fake: FakeAi,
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
                    "title": "Ulangan Rahasia Kelas", "subject_id": teacher.subject_id,
                    "duration_minutes": 30,
                })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    res.json.unwrap()["id"].as_str().unwrap().parse().unwrap()
}

fn params() -> Value {
    json!({
        "level": "smp", "grade": 8, "subject": "Matematika", "topic": TOPIC,
        "difficulty": "medium", "option_count": 4, "question_count": 3,
    })
}

fn relevance(verdict: &str) -> Reply {
    let suggestions: &[&str] = if verdict == "relevant" {
        &[]
    } else {
        &["Persamaan linear satu variabel"]
    };
    Reply::tool(
        json!({ "verdict": verdict, "reason": "Alasan dari AI", "suggestions": suggestions }),
        100,
        20,
    )
}

fn question(number: usize, options: usize, answer_index: i64) -> Value {
    let options: Vec<String> = (1..=options)
        .map(|o| format!("Pilihan {o} soal {number}"))
        .collect();
    json!({ "text": format!("Soal nomor {number}"), "options": options, "answer_index": answer_index })
}

fn questions(items: Vec<Value>) -> Reply {
    Reply::tool(json!({ "questions": items }), 300, 200)
}

fn three_questions() -> Reply {
    questions(vec![
        question(1, 4, 0),
        question(2, 4, 3),
        question(3, 4, 1),
    ])
}

fn is_final(generation: &Value) -> bool {
    generation.get("poll_after_ms").is_none()
}

impl Ctx {
    async fn new() -> Self {
        Self::with_config(|_| {}).await
    }

    async fn with_config(change: impl FnOnce(&mut boemi_infra::Config)) -> Self {
        let app = TestApp::spawn().await;
        app.complete_setup().await;
        let fake = FakeAi::spawn().await;
        let (router, _) = router_with_ai_config(&app, &fake.url, Some(AI_SECRET_KEY), change);
        let admin = app.login("admin", DEFAULT_PASSWORD).await;
        let teacher = teacher_with_assignment(&app, "guru-ai").await;
        let room = create_room(&app, &teacher).await;
        Self {
            app,
            router,
            fake,
            admin,
            teacher,
            room,
        }
    }

    /// Connects the fake provider and activates the feature.
    async fn connected() -> Self {
        let ctx = Self::new().await;
        ctx.connect(json!({ "daily_limit": 50 })).await;
        ctx
    }

    async fn send(&self, req: TestRequest) -> TestResponse {
        self.app.send_via(self.router.clone(), req).await
    }

    async fn admin(&self, method: Method, path: &str, body: Option<Value>) -> Value {
        let mut req = TestRequest::new(method, &format!("/api/v1{path}")).session(&self.admin);
        if let Some(body) = body {
            req = req.json(body);
        }
        let res = self.send(req).await;
        assert_eq!(res.status, StatusCode::OK, "{path}: {:?}", res.json);
        res.json.unwrap()
    }

    async fn connect(&self, patch: Value) {
        self.admin(
            Method::POST,
            "/admin/ai/test",
            Some(json!({ "provider": "anthropic", "api_key": KEY })),
        )
        .await;
        let mut body = json!({
            "provider": "anthropic", "model": "model-a", "api_key": KEY,
            "daily_limit": 5, "consent": true,
        });
        for (key, value) in patch.as_object().unwrap() {
            body[key] = value.clone();
        }
        self.admin(Method::PUT, "/admin/ai", Some(body)).await;
        self.fake.forget_seen();
    }

    fn base(&self) -> String {
        format!("/api/v1/teacher/rooms/{}", self.room)
    }

    async fn teacher_get(&self, path: &str) -> TestResponse {
        self.send(TestRequest::get(&format!("{}{path}", self.base())).session(&self.teacher.cookie))
            .await
    }

    async fn teacher_post(&self, path: &str, body: Option<Value>) -> TestResponse {
        let mut req =
            TestRequest::post(&format!("{}{path}", self.base())).session(&self.teacher.cookie);
        if let Some(body) = body {
            req = req.json(body);
        }
        self.send(req).await
    }

    async fn start(&self, body: Value) -> TestResponse {
        self.teacher_post("/ai-generations", Some(body)).await
    }

    /// Registers a request and returns its id.
    async fn started(&self) -> String {
        let res = self.start(params()).await;
        assert_eq!(res.status, StatusCode::ACCEPTED, "{:?}", res.json);
        res.str("id").to_owned()
    }

    async fn generation(&self, id: &str) -> Value {
        let res = self.teacher_get(&format!("/ai-generations/{id}")).await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
        res.json.unwrap()
    }

    /// Polls like the client does until `done` holds.
    async fn wait_until(&self, id: &str, done: impl Fn(&Value) -> bool) -> Value {
        for _ in 0..400 {
            let generation = self.generation(id).await;
            if done(&generation) {
                return generation;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!(
            "permintaan {id} tidak selesai: {:?}",
            self.generation(id).await
        );
    }

    async fn finished(&self, id: &str) -> Value {
        self.wait_until(id, is_final).await
    }

    /// One whole request with the scripted answers; returns the final state.
    async fn run(&self, replies: Vec<Reply>) -> Value {
        for reply in replies {
            self.fake.push(reply);
        }
        let id = self.started().await;
        self.finished(&id).await
    }

    async fn status(&self) -> Value {
        let res = self.teacher_get("/ai-status").await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
        res.json.unwrap()
    }

    async fn question_count(&self) -> usize {
        let res = self.teacher_get("/questions").await;
        assert_eq!(res.status, StatusCode::OK);
        res.json.unwrap()["items"].as_array().unwrap().len()
    }

    async fn insert_generation(
        &self,
        status: &str,
        tokens: i64,
        finished_hours_ago: Option<i64>,
    ) -> Uuid {
        let now = OffsetDateTime::now_utc();
        let today = now.to_offset(self.app.config().report_utc_offset).date();
        let id = Uuid::now_v7();
        let drafts = (status == "succeeded").then(|| {
            json!([{ "body": "Draf lama", "options": [
                { "body": "a", "is_correct": true }, { "body": "b", "is_correct": false },
                { "body": "c", "is_correct": false },
            ]}])
        });
        sqlx::query(
            "INSERT INTO ai_generations (id, teacher_id, room_id, params, provider, model,
                 prompt_version, status, input_tokens, counts_toward_quota, quota_day, drafts,
                 produced_count, requested_count, finished_at)
             VALUES ($1, $2, $3, $4, 'anthropic', 'model-a', 'soal-pg-v1', $5, $6, $7, $8, $9,
                 1, 1, $10)",
        )
        .bind(id)
        .bind(self.teacher.teacher_id)
        .bind(self.room)
        .bind(params())
        .bind(status)
        .bind(tokens)
        .bind(status == "succeeded")
        .bind(today)
        .bind(drafts)
        .bind(finished_hours_ago.map(|hours| now - time::Duration::hours(hours)))
        .execute(self.app.pool())
        .await
        .unwrap();
        id
    }

    async fn audit_count(&self, action: &str) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE action = $1")
            .bind(action)
            .fetch_one(self.app.pool())
            .await
            .unwrap()
    }

    async fn lock_room(&self) {
        sqlx::query("UPDATE rooms SET locked_at = now() WHERE id = $1")
            .bind(self.room)
            .execute(self.app.pool())
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn demo_request_runs_from_register_to_saved_questions() {
    let ctx = Ctx::connected().await;
    ctx.fake.push(relevance("relevant"));
    // One of four questions has twin options and is dropped by the server.
    let mut twin = question(4, 4, 0);
    twin["options"] = json!(["Sama", "sama ", "Lain", "Beda"]);
    ctx.fake.push(questions(vec![
        question(1, 4, 0),
        question(2, 4, 3),
        twin,
        question(3, 4, 1),
    ]));

    let mut body = params();
    body["question_count"] = json!(4);
    let res = ctx.start(body).await;
    assert_eq!(res.status, StatusCode::ACCEPTED, "{:?}", res.json);
    let id = res.str("id").to_owned();
    assert_eq!(res.i64("poll_after_ms"), 2000);
    assert!(matches!(
        res.str("status"),
        "relevance_check" | "generating" | "succeeded"
    ));
    let location = res.headers["location"].to_str().unwrap();
    assert_eq!(
        location,
        format!("/api/v1/teacher/rooms/{}/ai-generations/{id}", ctx.room)
    );

    let done = ctx.finished(&id).await;
    assert_eq!(done["status"], "succeeded", "{done}");
    assert_eq!(done["requested_count"], 4);
    assert_eq!(done["produced_count"], 3);
    assert_eq!(done["discarded_count"], 1);
    assert_eq!(done["saved_count"], 0);
    assert_eq!(done["relevance"]["verdict"], "relevant");
    assert_eq!(done["params"]["topic"], TOPIC);
    assert!(done["drafts_expire_at"].is_string());
    let drafts = done["drafts"].as_array().unwrap().clone();
    assert_eq!(drafts.len(), 3);
    for draft in &drafts {
        let keys = draft["options"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|o| o["is_correct"] == true)
            .count();
        assert_eq!(keys, 1, "{draft}");
    }
    // `answer_index` 3 of the second question became the fourth option.
    assert_eq!(drafts[1]["options"][3]["is_correct"], true);
    assert!(!done.to_string().contains("answer_index"));

    // Quota: one of 50 used. Tokens of both calls are recorded.
    let status = ctx.status().await;
    assert_eq!(status["remaining_today"], 49);
    assert_eq!(status["active_generation_id"], Value::Null);
    let (input, output): (i64, i64) = sqlx::query_as(
        "SELECT input_tokens, output_tokens FROM ai_generations WHERE id = $1::uuid",
    )
    .bind(&id)
    .fetch_one(ctx.app.pool())
    .await
    .unwrap();
    assert_eq!((input, output), (400, 220));

    // Nothing was written to the room by the AI.
    assert_eq!(ctx.question_count().await, 0);

    // The teacher accepts all drafts and saves.
    let res = ctx
        .teacher_post(
            "/questions/batch",
            Some(json!({ "questions": drafts, "generation_id": id })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    assert_eq!(res.i64("question_count"), 3);
    let res = ctx.teacher_get("/questions").await;
    let items = res.json.unwrap()["items"].as_array().unwrap().clone();
    let bodies: Vec<&str> = items.iter().map(|q| q["body"].as_str().unwrap()).collect();
    assert_eq!(bodies, ["Soal nomor 1", "Soal nomor 2", "Soal nomor 3"]);
    assert_eq!(items[2]["position"], 3);
    assert_eq!(items[1]["options"][3]["is_correct"], true);

    let saved = ctx.generation(&id).await;
    assert_eq!(saved["saved_count"], 3);
    assert_eq!(saved["drafts"], json!([]));

    // Saving the same request again is refused and adds nothing.
    let res = ctx
        .teacher_post(
            "/questions/batch",
            Some(json!({ "questions": [drafts[0]], "generation_id": id })),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        res.field_message("generation_id").is_some(),
        "{:?}",
        res.json
    );
    assert_eq!(ctx.question_count().await, 3);

    assert_eq!(ctx.audit_count("ai.generation_finished").await, 1);
    assert_eq!(ctx.audit_count("room.questions_batch_added").await, 1);
    let audit: String = sqlx::query_scalar("SELECT payload::text FROM audit_logs WHERE action LIKE 'ai.%' OR action LIKE 'room.questions%'")
        .fetch_one(ctx.app.pool())
        .await
        .unwrap();
    assert!(!audit.contains(KEY));
}

#[tokio::test]
async fn provider_only_receives_the_question_parameters() {
    let ctx = Ctx::connected().await;
    let done = ctx
        .run(vec![relevance("relevant"), three_questions()])
        .await;
    assert_eq!(done["status"], "succeeded");
    let seen = ctx.fake.seen();
    assert_eq!(seen.len(), 2);
    for call in &seen {
        assert_eq!(call.path, "/v1/messages");
        assert_eq!(call.api_key.as_deref(), Some(KEY));
        assert!(call.body.contains(TOPIC));
        assert!(call.body.contains("Matematika"));
        // No teacher, room, or school data leaves the server.
        for private in [
            "guru-ai",
            "Ulangan Rahasia Kelas",
            "Mapel guru-ai",
            "K-guru-ai",
        ] {
            assert!(
                !call.body.contains(private),
                "{private} terkirim ke provider"
            );
        }
        let body: Value = serde_json::from_str(&call.body).unwrap();
        assert_eq!(body["model"], "model-a");
        // Only parameters every current model accepts (claude-fable-5-2
        // rejects forced tool_choice, prefill, sampling, explicit thinking).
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
        assert_eq!(body["output_config"]["format"]["type"], "json_schema");
        assert!(body["output_config"]["format"]["schema"]["properties"].is_object());
    }
    let first: Value = serde_json::from_str(&seen[0].body).unwrap();
    let second: Value = serde_json::from_str(&seen[1].body).unwrap();
    assert_eq!(first["max_tokens"], RELEVANCE_MAX_TOKENS);
    assert_eq!(second["max_tokens"], generate_max_tokens(3, 4));
    // Counts and lengths are not part of structured output; the server
    // enforces them when it validates the answer.
    let options = &second["output_config"]["format"]["schema"]["properties"]["questions"]["items"]
        ["properties"]["options"];
    assert_eq!(options["type"], "array");
    assert!(options.get("maxItems").is_none());
    // The key never appears in what the teacher receives.
    assert!(!done.to_string().contains(KEY));
    assert!(!ctx.status().await.to_string().contains(KEY));
}

#[tokio::test]
async fn quota_only_shrinks_for_succeeded_requests() {
    let ctx = Ctx::connected().await;

    // Blocked by relevance.
    let blocked = ctx.run(vec![relevance("irrelevant")]).await;
    assert_eq!(blocked["status"], "blocked", "{blocked}");
    assert_eq!(blocked["relevance"]["reason"], "Alasan dari AI");
    assert_eq!(
        blocked["relevance"]["suggestions"][0],
        "Persamaan linear satu variabel"
    );
    assert_eq!(blocked["drafts"], json!([]));
    assert_eq!(
        ctx.fake.hits(),
        1,
        "tidak ada panggilan generate setelah diblokir"
    );

    // Failed: the provider stays down through both retries.
    let failed = ctx
        .run(vec![
            relevance("relevant"),
            Reply::error(503, "overloaded_error", PROVIDER_SECRET_TEXT),
            Reply::error(500, "api_error", PROVIDER_SECRET_TEXT),
            Reply::error(502, "api_error", PROVIDER_SECRET_TEXT),
        ])
        .await;
    assert_eq!(failed["status"], "failed", "{failed}");
    assert_eq!(failed["error_code"], "provider_error");
    assert!(!failed.to_string().contains(PROVIDER_SECRET_TEXT));

    // Cancelled while the provider is still answering.
    ctx.fake
        .push(relevance("relevant").delayed(Duration::from_millis(800)));
    let id = ctx.started().await;
    let res = ctx
        .teacher_post(&format!("/ai-generations/{id}/cancel"), None)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.str("status"), "cancelled");
    assert!(res.json.as_ref().unwrap().get("poll_after_ms").is_none());
    // Idempotent.
    let res = ctx
        .teacher_post(&format!("/ai-generations/{id}/cancel"), None)
        .await;
    assert_eq!(res.str("status"), "cancelled");

    let status = ctx.status().await;
    assert_eq!(status["remaining_today"], 50, "jatah tidak boleh berkurang");
    assert_eq!(
        status["available"], true,
        "galat sementara tidak membuat fitur Bermasalah"
    );
    let counted: i64 =
        sqlx::query_scalar("SELECT count(*) FROM ai_generations WHERE counts_toward_quota")
            .fetch_one(ctx.app.pool())
            .await
            .unwrap();
    assert_eq!(counted, 0);
    // Tokens of the calls that did answer still show up in usage (FR-92).
    let tokens: i64 =
        sqlx::query_scalar("SELECT sum(input_tokens + output_tokens)::bigint FROM ai_generations")
            .fetch_one(ctx.app.pool())
            .await
            .unwrap();
    assert_eq!(tokens, 240);
    assert_eq!(ctx.audit_count("ai.generation_finished").await, 3);
    ctx.fake.reset();

    // A success then does use one.
    let done = ctx
        .run(vec![relevance("relevant"), three_questions()])
        .await;
    assert_eq!(done["status"], "succeeded");
    assert_eq!(ctx.status().await["remaining_today"], 49);
}

#[tokio::test]
async fn transient_failures_are_retried_and_then_succeed() {
    let ctx = Ctx::connected().await;
    let done = ctx
        .run(vec![
            Reply::error(429, "rate_limit_error", "pelan-pelan"),
            relevance("relevant"),
            Reply::error(529, "overloaded_error", "sibuk"),
            Reply::error(500, "api_error", "galat"),
            three_questions(),
        ])
        .await;
    assert_eq!(done["status"], "succeeded", "{done}");
    assert_eq!(ctx.fake.hits(), 5);
    assert_eq!(ctx.fake.pending(), 0);
}

#[tokio::test]
async fn rejected_key_fails_at_once_and_marks_the_feature_as_problem() {
    let ctx = Ctx::connected().await;
    let failed = ctx
        .run(vec![
            Reply::error(401, "authentication_error", PROVIDER_SECRET_TEXT),
            relevance("relevant"),
        ])
        .await;
    assert_eq!(failed["status"], "failed", "{failed}");
    assert_eq!(failed["error_code"], "config_error");
    assert_eq!(ctx.fake.hits(), 1, "galat permanen tidak dicoba ulang");
    assert!(!failed.to_string().contains(PROVIDER_SECRET_TEXT));
    ctx.fake.reset();

    let status = ctx.status().await;
    assert_eq!(status["available"], false);
    assert_eq!(status["unavailable_reason"], "problem");
    assert_eq!(status["remaining_today"], 50);
    let config = ctx.admin(Method::GET, "/admin/ai", None).await;
    assert_eq!(config["status"], "problem");
    assert_eq!(config["last_error_code"], "invalid_key");
    assert!(!config.to_string().contains(PROVIDER_SECRET_TEXT));

    let res = ctx.start(params()).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("AI_DISABLED"));
}

async fn verified_mode(app: &TestApp) -> Option<String> {
    sqlx::query_scalar("SELECT verified_mode FROM ai_config")
        .fetch_one(app.pool())
        .await
        .unwrap()
}

fn message_bodies(fake: &FakeAi) -> Vec<Value> {
    fake.seen()
        .iter()
        .filter(|call| call.path == "/v1/messages")
        .map(|call| serde_json::from_str(&call.body).unwrap())
        .collect()
}

/// The model stopped accepting structured output and forced tools after the
/// configuration was saved: the request steps down, succeeds, and the next
/// request starts on the shape that worked.
#[tokio::test]
async fn refused_request_shapes_step_down_and_the_working_one_is_remembered() {
    let ctx = Ctx::connected().await;
    assert_eq!(
        verified_mode(&ctx.app).await.as_deref(),
        Some("anthropic.structured")
    );
    ctx.fake
        .set(|b| b.refuse = vec!["output_config", "tool_choice"]);
    let done = ctx
        .run(vec![relevance("relevant"), three_questions()])
        .await;
    assert_eq!(done["status"], "succeeded", "{done}");
    let calls = message_bodies(&ctx.fake);
    // Relevance: structured (400), forced tool (400), auto tool (answer).
    // Questions: straight to auto tool.
    assert_eq!(calls.len(), 4);
    assert!(calls[0].get("output_config").is_some());
    assert_eq!(calls[1]["tool_choice"]["type"], "tool");
    for call in &calls[2..] {
        assert!(call.get("tool_choice").is_none());
        assert!(call["tools"][0]["input_schema"].is_object());
    }
    assert_eq!(
        verified_mode(&ctx.app).await.as_deref(),
        Some("anthropic.auto_tool")
    );
    // Quota counted once, nothing marked as a problem.
    let status = ctx.status().await;
    assert_eq!(status["available"], true);
    assert_eq!(status["remaining_today"], 49);

    ctx.fake.forget_seen();
    let done = ctx
        .run(vec![relevance("relevant"), three_questions()])
        .await;
    assert_eq!(done["status"], "succeeded", "{done}");
    assert_eq!(
        message_bodies(&ctx.fake).len(),
        2,
        "tidak membayar penolakan lagi"
    );
}

/// No shape known and every shape refused: the model cannot be used. The
/// teacher is sent to the super admin, the feature becomes "Bermasalah".
#[tokio::test]
async fn model_refusing_every_shape_fails_as_a_configuration_problem() {
    let ctx = Ctx::connected().await;
    sqlx::query("UPDATE ai_config SET verified_mode = NULL")
        .execute(ctx.app.pool())
        .await
        .unwrap();
    ctx.fake.set(|b| b.refuse = vec!["messages"]);
    let failed = ctx.run(vec![relevance("relevant")]).await;
    assert_eq!(failed["status"], "failed", "{failed}");
    assert_eq!(failed["error_code"], "config_error");
    assert_eq!(message_bodies(&ctx.fake).len(), 4, "satu kali per bentuk");
    assert_eq!(ctx.fake.pending(), 1, "jawaban tidak pernah diminta");
    let status = ctx.status().await;
    assert_eq!(status["unavailable_reason"], "problem");
    assert_eq!(status["remaining_today"], 50);
    let config = ctx.admin(Method::GET, "/admin/ai", None).await;
    assert_eq!(config["last_error_code"], "model_unsupported");
}

/// A known shape refused for one request (with every other shape): that
/// request fails as a provider error, but the configuration that worked is
/// not switched off for the whole school.
#[tokio::test]
async fn known_shape_refused_once_fails_the_request_only() {
    let ctx = Ctx::connected().await;
    ctx.fake.set(|b| b.refuse = vec!["messages"]);
    let failed = ctx.run(vec![relevance("relevant")]).await;
    assert_eq!(failed["status"], "failed", "{failed}");
    assert_eq!(failed["error_code"], "provider_error");
    assert_eq!(message_bodies(&ctx.fake).len(), 4);
    ctx.fake.reset();
    let status = ctx.status().await;
    assert_eq!(status["available"], true);
    assert_eq!(
        verified_mode(&ctx.app).await.as_deref(),
        Some("anthropic.structured")
    );
}

#[tokio::test]
async fn answers_outside_the_schema_are_retried_once_then_fail() {
    let ctx = Ctx::connected().await;
    let missing_field =
        json!({ "questions": [{ "text": "Soal", "options": ["a", "b", "c", "d"] }] });
    let extra_field = json!({ "questions": [{
        "text": "Soal", "options": ["a", "b", "c", "d"], "answer_index": 0, "explanation": "x",
    }] });

    // Not JSON once, then a valid answer.
    let done = ctx
        .run(vec![
            relevance("relevant"),
            Reply::text("Tentu, ini soalnya."),
            three_questions(),
        ])
        .await;
    assert_eq!(done["status"], "succeeded", "{done}");

    // Unusable answers: one schema retry, then one top-up round with its own
    // retry, then the request fails (temuan 2026-12-09, 3.4).
    for (name, bad) in [
        ("bukan JSON", Reply::text("Maaf.")),
        ("field kurang", Reply::tool(missing_field, 10, 10)),
    ] {
        ctx.fake.forget_seen();
        let failed = ctx
            .run(vec![
                relevance("relevant"),
                bad.clone(),
                bad.clone(),
                bad.clone(),
                bad,
                three_questions(),
            ])
            .await;
        assert_eq!(failed["status"], "failed", "{name}: {failed}");
        assert_eq!(failed["error_code"], "invalid_output", "{name}");
        assert_eq!(
            ctx.fake.hits(),
            5,
            "{name}: dua putaran, masing-masing satu coba ulang"
        );
        ctx.fake.reset();
    }
    // A field the schema does not name is ignored, not a reason to fail
    // (temuan 2026-12-09, F).
    ctx.fake.forget_seen();
    let done = ctx
        .run(vec![
            relevance("relevant"),
            Reply::tool(extra_field, 10, 10),
        ])
        .await;
    assert_eq!(done["status"], "succeeded", "{done}");
    assert_eq!(done["produced_count"], 1);
    ctx.fake.reset();
    // Only the successful requests used quota.
    assert_eq!(ctx.status().await["remaining_today"], 48);
}

#[tokio::test]
async fn questions_breaking_a_rule_are_discarded_one_by_one() {
    let ctx = Ctx::connected().await;
    let latex =
        json!({ "text": "Hitung $x^2$", "options": ["a", "b", "c", "d"], "answer_index": 0 });
    let done = ctx
        .run(vec![
            relevance("relevant"),
            questions(vec![
                question(1, 4, 0),
                question(2, 4, 7),
                question(3, 5, 0),
            ]),
        ])
        .await;
    assert_eq!(done["status"], "succeeded", "{done}");
    assert_eq!(done["produced_count"], 1);
    assert_eq!(
        done["discarded_count"], 2,
        "indeks di luar rentang dan jumlah opsi salah"
    );

    // More questions than asked are cut, not counted as discarded.
    let done = ctx
        .run(vec![
            relevance("relevant"),
            questions((1..=5).map(|n| question(n, 4, 0)).collect()),
        ])
        .await;
    assert_eq!(done["produced_count"], 3);
    assert_eq!(done["discarded_count"], 0);

    // Fewer than asked: what passed is shown (PRD 5.4).
    let done = ctx
        .run(vec![
            relevance("relevant"),
            questions(vec![question(1, 4, 0)]),
        ])
        .await;
    assert_eq!(done["status"], "succeeded");
    assert_eq!(done["requested_count"], 3);
    assert_eq!(done["produced_count"], 1);

    // Nothing passes: failed, no quota (PRD 5.4).
    let failed = ctx
        .run(vec![
            relevance("relevant"),
            questions(vec![question(1, 3, 0), question(2, 4, -1), latex]),
        ])
        .await;
    assert_eq!(failed["status"], "failed", "{failed}");
    assert_eq!(failed["error_code"], "invalid_output");
    assert_eq!(ctx.status().await["remaining_today"], 47);
}

/// An Anthropic answer that stopped at the output cap (`stop_reason:
/// max_tokens`), with `text` as far as it got.
fn cut_off(text: &str) -> Reply {
    Reply::ok(json!({
        "content": [{ "type": "text", "text": text }],
        "stop_reason": "max_tokens",
        "usage": { "input_tokens": 10, "output_tokens": 4700 },
    }))
}

/// Temuan 2026-12-09 (production): 10 hard questions stopped at the cap twice
/// and the request failed `invalid_output`. Now a cut-off answer is asked
/// again with a doubled cap, and complete questions before the cut count.
#[tokio::test]
async fn cut_off_answers_get_a_larger_cap_and_keep_complete_questions() {
    let ctx = Ctx::connected().await;
    let salvaged = format!(
        r#"{{"questions":[{},{},{{"text":"Soal terpo"#,
        question(1, 4, 0),
        question(2, 4, 1)
    );
    let done = ctx
        .run(vec![
            relevance("relevant"),
            cut_off(""),
            cut_off(&salvaged),
            questions(vec![question(3, 4, 2)]),
        ])
        .await;
    assert_eq!(done["status"], "succeeded", "{done}");
    assert_eq!(done["produced_count"], 3);
    let bodies = message_bodies(&ctx.fake);
    let caps: Vec<u64> = bodies[1..]
        .iter()
        .map(|b| b["max_tokens"].as_u64().unwrap())
        .collect();
    let start = u64::from(generate_max_tokens(3, 4));
    // Doubled after each cut; the top-up for the last question starts from
    // the raised cap.
    assert_eq!(caps, [start, start * 2, start * 4]);
}

#[tokio::test]
async fn answers_cut_off_at_the_ceiling_fail_as_output_truncated() {
    let ctx = Ctx::connected().await;
    // Every answer stops at the cap without a complete question.
    let mut replies = vec![relevance("relevant")];
    replies.extend((0..12).map(|_| cut_off(r#"{"questions":[{"text":"So"#)));
    let failed = ctx.run(replies).await;
    assert_eq!(failed["status"], "failed", "{failed}");
    assert_eq!(failed["error_code"], "output_truncated");
    let caps: Vec<u64> = message_bodies(&ctx.fake)[1..]
        .iter()
        .map(|b| b["max_tokens"].as_u64().unwrap())
        .collect();
    assert_eq!(
        caps.last().copied(),
        Some(u64::from(GENERATE_MAX_TOKENS_CAP))
    );
    assert_eq!(ctx.status().await["remaining_today"], 50);
}

/// Temuan 2026-12-09, D: a cap over the model's limit is answered with the
/// limit, on the same request shape; the remembered shape is unchanged.
#[tokio::test]
async fn a_cap_over_the_model_limit_is_lowered_on_the_same_shape() {
    let ctx = Ctx::connected().await;
    let done = ctx
        .run(vec![
            relevance("relevant"),
            Reply::error(
                400,
                "invalid_request_error",
                "max_tokens: 9100 > 4096, which is the maximum allowed number of output tokens for model-a",
            ),
            three_questions(),
        ])
        .await;
    assert_eq!(done["status"], "succeeded", "{done}");
    let bodies = message_bodies(&ctx.fake);
    assert_eq!(bodies.len(), 3);
    assert_eq!(bodies[2]["max_tokens"], 4096);
    assert!(bodies[2].get("output_config").is_some(), "bentuk yang sama");
    assert_eq!(
        verified_mode(&ctx.app).await.as_deref(),
        Some("anthropic.structured")
    );
}

/// Temuan 2026-12-09, I: a 200 carrying an error is retried like the
/// provider error it is, not read as an empty answer.
#[tokio::test]
async fn an_error_inside_a_success_answer_is_retried() {
    let ctx = Ctx::connected().await;
    let done = ctx
        .run(vec![
            relevance("relevant"),
            Reply::ok(json!({ "error": { "type": "overloaded_error", "message": "Overloaded" } })),
            three_questions(),
        ])
        .await;
    assert_eq!(done["status"], "succeeded", "{done}");
    assert_eq!(done["produced_count"], 3);
}

#[tokio::test]
async fn slow_provider_ends_as_timeout_without_using_quota() {
    let ctx = Ctx::with_config(|config| config.ai_timeout_seconds = 1).await;
    ctx.connect(json!({})).await;
    // Every try of the call runs out of its own budget.
    ctx.fake.set(|b| b.delay = Duration::from_secs(4));
    let failed = ctx.run(vec![relevance("relevant")]).await;
    assert_eq!(failed["status"], "failed", "{failed}");
    assert_eq!(failed["error_code"], "timeout");
    let status = ctx.status().await;
    assert_eq!(status["remaining_today"], 5);
    assert_eq!(status["available"], true);
    assert_eq!(status["active_generation_id"], Value::Null);
}

#[tokio::test]
async fn two_simultaneous_requests_leave_one_running() {
    let ctx = Ctx::connected().await;
    ctx.fake
        .push(relevance("relevant").delayed(Duration::from_millis(400)));
    ctx.fake.push(three_questions());
    let (a, b) = tokio::join!(ctx.start(params()), ctx.start(params()));
    let (accepted, refused) = if a.status == StatusCode::ACCEPTED {
        (a, b)
    } else {
        (b, a)
    };
    assert_eq!(accepted.status, StatusCode::ACCEPTED, "{:?}", accepted.json);
    assert_eq!(refused.status, StatusCode::CONFLICT, "{:?}", refused.json);
    assert_eq!(refused.code(), Some("AI_GENERATE_IN_PROGRESS"));
    let id = accepted.str("id").to_owned();
    assert_eq!(refused.str("generation_id"), id);
    assert_eq!(ctx.status().await["active_generation_id"], json!(id));

    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM ai_generations")
        .fetch_one(ctx.app.pool())
        .await
        .unwrap();
    assert_eq!(rows, 1);
    assert_eq!(ctx.finished(&id).await["status"], "succeeded");
    // The slot is free again.
    let res = ctx.start(params()).await;
    assert_eq!(res.status, StatusCode::ACCEPTED);
}

#[tokio::test]
async fn partial_relevance_waits_for_the_teacher_and_expires() {
    let ctx = Ctx::connected().await;
    ctx.fake.push(relevance("partial"));
    let id = ctx.started().await;
    let waiting = ctx
        .wait_until(&id, |g| g["status"] == "awaiting_confirmation")
        .await;
    assert_eq!(waiting["relevance"]["verdict"], "partial");
    assert_eq!(
        waiting["relevance"]["suggestions"][0],
        "Persamaan linear satu variabel"
    );
    assert_eq!(waiting["poll_after_ms"], 2000);
    assert_eq!(ctx.fake.hits(), 1, "belum ada panggilan generate");
    // Still the teacher's one running request.
    let res = ctx.start(params()).await;
    assert_eq!(res.code(), Some("AI_GENERATE_IN_PROGRESS"));

    ctx.fake.push(three_questions());
    let res = ctx
        .teacher_post(&format!("/ai-generations/{id}/confirm"), None)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let done = ctx.finished(&id).await;
    assert_eq!(done["status"], "succeeded", "{done}");
    assert_eq!(done["relevance"]["verdict"], "partial");
    // Confirming again changes nothing and starts no second run.
    let res = ctx
        .teacher_post(&format!("/ai-generations/{id}/confirm"), None)
        .await;
    assert_eq!(res.str("status"), "succeeded");
    assert_eq!(ctx.fake.hits(), 2);

    // A warning nobody answers for 10 minutes frees the slot.
    ctx.fake.push(relevance("partial"));
    let id = ctx.started().await;
    ctx.wait_until(&id, |g| g["status"] == "awaiting_confirmation")
        .await;
    let stale = (OffsetDateTime::now_utc() - time::Duration::minutes(11))
        .format(&Rfc3339)
        .unwrap();
    sqlx::query(
        "UPDATE ai_generations SET relevance = jsonb_set(relevance, '{decided_at}', to_jsonb($2::text))
         WHERE id = $1::uuid",
    )
    .bind(&id)
    .bind(stale)
    .execute(ctx.app.pool())
    .await
    .unwrap();
    let expired = ctx.generation(&id).await;
    assert_eq!(expired["status"], "cancelled", "{expired}");
    assert_eq!(expired["error_code"], "confirmation_expired");
    let res = ctx
        .teacher_post(&format!("/ai-generations/{id}/confirm"), None)
        .await;
    assert_eq!(
        res.str("status"),
        "cancelled",
        "konfirmasi terlambat tidak menghidupkan lagi"
    );
    assert_eq!(ctx.status().await["remaining_today"], 49);
    assert_eq!(ctx.start(params()).await.status, StatusCode::ACCEPTED);
}

#[tokio::test]
async fn drafts_are_readable_only_by_the_owning_teacher() {
    let ctx = Ctx::connected().await;
    let done = ctx
        .run(vec![relevance("relevant"), three_questions()])
        .await;
    let id = done["id"].as_str().unwrap().to_owned();
    let path = format!("{}/ai-generations/{id}", ctx.base());

    let other = teacher_with_assignment(&ctx.app, "guru-lain").await;
    let other_room = create_room(&ctx.app, &other).await;
    for (method, suffix) in [
        (Method::GET, ""),
        (Method::POST, "/confirm"),
        (Method::POST, "/cancel"),
    ] {
        let res = ctx
            .send(
                TestRequest::new(method.clone(), &format!("{path}{suffix}")).session(&other.cookie),
            )
            .await;
        assert_eq!(res.status, StatusCode::FORBIDDEN, "{method} {suffix}");
        assert!(!String::from_utf8_lossy(&res.bytes).contains("Soal nomor"));
    }
    // Through the other teacher's own room the request does not exist.
    let res = ctx
        .send(
            TestRequest::get(&format!(
                "/api/v1/teacher/rooms/{other_room}/ai-generations/{id}"
            ))
            .session(&other.cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    // Nor can the other teacher save it into their room, or into this one.
    let draft = done["drafts"][0].clone();
    let res = ctx
        .send(
            TestRequest::post(&format!(
                "/api/v1/teacher/rooms/{other_room}/questions/batch"
            ))
            .session(&other.cookie)
            .json(json!({ "questions": [draft], "generation_id": id })),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(res.field_message("generation_id").is_some());
    let res = ctx
        .send(
            TestRequest::post(&format!("{}/questions/batch", ctx.base()))
                .session(&other.cookie)
                .json(json!({ "questions": [draft] })),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    for role in [Role::Student, Role::Proctor] {
        let username = format!("u-{}", role.as_str());
        UserBuilder::new(role)
            .username(&username)
            .insert(&ctx.app)
            .await;
        let cookie = ctx.app.login(&username, DEFAULT_PASSWORD).await;
        for (method, target) in [
            (Method::GET, path.clone()),
            (Method::POST, format!("{}/ai-generations", ctx.base())),
            (Method::POST, format!("{}/questions/batch", ctx.base())),
        ] {
            let res = ctx
                .send(
                    TestRequest::new(method.clone(), &target)
                        .session(&cookie)
                        .json(params()),
                )
                .await;
            assert_eq!(
                res.status,
                StatusCode::FORBIDDEN,
                "{role:?} {method} {target}"
            );
        }
    }
    let res = ctx.send(TestRequest::get(&path).session(&ctx.admin)).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN, "super admin");
    let res = ctx.send(TestRequest::get(&path)).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);

    let res = ctx
        .teacher_get(&format!("/ai-generations/{}", Uuid::now_v7()))
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn daily_and_monthly_limits_refuse_with_the_reset_time() {
    let ctx = Ctx::new().await;
    ctx.connect(json!({ "daily_limit": 2 })).await;
    ctx.insert_generation("succeeded", 0, Some(0)).await;
    ctx.insert_generation("failed", 0, Some(0)).await;
    ctx.insert_generation("succeeded", 0, Some(0)).await;
    let status = ctx.status().await;
    assert_eq!(status["remaining_today"], 0);
    let resets_at = status["quota_resets_at"].as_str().unwrap().to_owned();

    let res = ctx.start(params()).await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS, "{:?}", res.json);
    assert_eq!(res.code(), Some("AI_DAILY_LIMIT_REACHED"));
    let body = res.json.unwrap();
    let at = OffsetDateTime::parse(body["resets_at"].as_str().unwrap(), &Rfc3339).unwrap();
    assert_eq!(at, OffsetDateTime::parse(&resets_at, &Rfc3339).unwrap());
    let now = OffsetDateTime::now_utc();
    assert!(at > now && at <= now + time::Duration::hours(24), "{at}");
    assert_eq!(ctx.fake.hits(), 0);

    // K9: the installation's monthly token limit.
    ctx.connect(json!({ "daily_limit": 50, "monthly_token_limit": 1000 }))
        .await;
    ctx.insert_generation("failed", 1000, Some(0)).await;
    let status = ctx.status().await;
    assert_eq!(status["available"], false);
    assert_eq!(status["unavailable_reason"], "monthly_limit");
    let res = ctx.start(params()).await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS, "{:?}", res.json);
    assert_eq!(res.code(), Some("AI_MONTHLY_LIMIT_REACHED"));
    let body = res.json.unwrap();
    let at = OffsetDateTime::parse(body["resets_at"].as_str().unwrap(), &Rfc3339).unwrap();
    assert!(at > now && at <= now + time::Duration::days(32), "{at}");
    assert_eq!(ctx.fake.hits(), 0);
}

#[tokio::test]
async fn registration_checks_feature_room_and_parameters() {
    let ctx = Ctx::new().await;
    // Not configured yet.
    let res = ctx.start(params()).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("AI_DISABLED"));
    assert_eq!(ctx.status().await["unavailable_reason"], "disabled");

    ctx.connect(json!({})).await;
    let res = ctx
        .start(json!({
            "level": "smp", "grade": 10, "subject": "Fisika", "topic": "abc",
            "difficulty": "easy", "option_count": 2, "question_count": 31,
        }))
        .await;
    assert_eq!(
        res.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{:?}",
        res.json
    );
    assert_eq!(res.field_message("grade"), Some("Pilih kelas."));
    assert_eq!(res.field_message("subject"), Some("Pilih mata pelajaran."));
    assert_eq!(
        res.field_message("topic"),
        Some("Isi bab atau subbab minimal 5 karakter.")
    );
    assert_eq!(
        res.field_message("option_count"),
        Some("Isi antara 3 dan 5")
    );
    assert_eq!(
        res.field_message("question_count"),
        Some("Isi antara 1 dan 30")
    );

    let other = teacher_with_assignment(&ctx.app, "guru-lain").await;
    let res = ctx
        .send(
            TestRequest::post(&format!("{}/ai-generations", ctx.base()))
                .session(&other.cookie)
                .json(params()),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = ctx
        .send(
            TestRequest::post(&format!(
                "/api/v1/teacher/rooms/{}/ai-generations",
                Uuid::now_v7()
            ))
            .session(&ctx.teacher.cookie)
            .json(params()),
        )
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    // Feature switched off by the super admin.
    ctx.admin(Method::POST, "/admin/ai/disable", None).await;
    let res = ctx.start(params()).await;
    assert_eq!(res.code(), Some("AI_DISABLED"));
    ctx.admin(Method::POST, "/admin/ai/enable", None).await;

    // A room that was ever active keeps its questions locked (FR-88).
    ctx.lock_room().await;
    let res = ctx.start(params()).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("ROOM_LOCKED"));
    assert_eq!(ctx.fake.hits(), 0);
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM ai_generations")
        .fetch_one(ctx.app.pool())
        .await
        .unwrap();
    assert_eq!(rows, 0);
}

#[tokio::test]
async fn room_activated_during_review_refuses_the_save() {
    let ctx = Ctx::connected().await;
    let done = ctx
        .run(vec![relevance("relevant"), three_questions()])
        .await;
    let id = done["id"].as_str().unwrap().to_owned();
    ctx.lock_room().await;
    let res = ctx
        .teacher_post(
            "/questions/batch",
            Some(json!({ "questions": done["drafts"], "generation_id": id })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{:?}", res.json);
    assert_eq!(res.code(), Some("ROOM_LOCKED"));
    assert_eq!(ctx.question_count().await, 0);
    let after = ctx.generation(&id).await;
    assert_eq!(after["saved_count"], 0);
    assert_eq!(
        after["drafts"].as_array().unwrap().len(),
        3,
        "draf tetap ada"
    );
}

#[tokio::test]
async fn batch_saves_everything_or_nothing() {
    let ctx = Ctx::with_config(|config| config.room_max_questions = 3).await;
    let item = |body: &str| {
        json!({ "body": body, "options": [
            { "body": "Benar", "is_correct": true }, { "body": "Salah", "is_correct": false },
        ]})
    };
    let batch = |questions: Vec<Value>| {
        ctx.teacher_post("/questions/batch", Some(json!({ "questions": questions })))
    };

    // Usable without a generation: the endpoint is general.
    let res = batch(vec![item("Satu"), item("Dua")]).await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    assert_eq!(res.i64("question_count"), 2);
    let saved = res.json.unwrap()["questions"].as_array().unwrap().clone();
    assert_eq!(saved[0]["position"], 1);
    assert_eq!(saved[1]["position"], 2);
    assert_eq!(saved[1]["options"][0]["is_correct"], true);

    // Past the room limit: nothing is saved, not even the one that fits.
    let res = batch(vec![item("Tiga"), item("Empat")]).await;
    assert_eq!(
        res.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{:?}",
        res.json
    );
    assert_eq!(
        res.field_message("questions"),
        Some("Maksimal 3 soal per room")
    );
    assert_eq!(ctx.question_count().await, 2);
    let res = batch(vec![item("A"), item("B"), item("C"), item("D")]).await;
    assert_eq!(
        res.field_message("questions"),
        Some("Maksimal 3 soal per room")
    );

    // One invalid question refuses the whole batch and names its place.
    let mut no_key = item("Tanpa kunci");
    no_key["options"][0]["is_correct"] = json!(false);
    let ctx2 = Ctx::new().await;
    let res = ctx2
        .teacher_post(
            "/questions/batch",
            Some(json!({ "questions": [item("Baik"), { "body": " ", "options": [] }, no_key] })),
        )
        .await;
    assert_eq!(
        res.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{:?}",
        res.json
    );
    assert!(res.field_message("questions[1].body").is_some());
    assert!(res.field_message("questions[1].options").is_some());
    assert!(res.field_message("questions[2].options").is_some());
    assert_eq!(ctx2.question_count().await, 0);

    let res = ctx2
        .teacher_post("/questions/batch", Some(json!({ "questions": [] })))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(res.field_message("questions").is_some());

    // An unknown generation id is refused without saving.
    let res = ctx2
        .teacher_post(
            "/questions/batch",
            Some(json!({ "questions": [item("Baik")], "generation_id": Uuid::now_v7() })),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(res.field_message("generation_id").is_some());
    assert_eq!(ctx2.question_count().await, 0);
}

#[tokio::test]
async fn room_almost_full_caps_the_request_size() {
    let ctx = Ctx::with_config(|config| config.room_max_questions = 5).await;
    ctx.connect(json!({})).await;
    let item = json!({ "body": "Soal", "options": [
        { "body": "Benar", "is_correct": true }, { "body": "Salah", "is_correct": false },
    ]});
    let res = ctx
        .teacher_post(
            "/questions/batch",
            Some(json!({ "questions": [item, item, item] })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED);
    assert_eq!(ctx.status().await["room_capacity_left"], 2);
    let res = ctx.start(params()).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("question_count"),
        Some("Isi antara 1 dan 2")
    );
    let mut body = params();
    body["question_count"] = json!(2);
    ctx.fake.push(relevance("relevant"));
    ctx.fake
        .push(questions(vec![question(1, 4, 0), question(2, 4, 0)]));
    assert_eq!(ctx.start(body).await.status, StatusCode::ACCEPTED);
}

#[tokio::test]
async fn school_limit_caps_the_request_size_in_both_directions() {
    // Not chosen yet: 30, as before the setting existed.
    let ctx = Ctx::new().await;
    ctx.connect(json!({})).await;
    assert_eq!(ctx.status().await["max_questions_per_request"], 30);
    let mut body = params();
    body["question_count"] = json!(31);
    let res = ctx.start(body.clone()).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("question_count"),
        Some("Isi antara 1 dan 30")
    );

    // Lowered by the super admin.
    ctx.connect(json!({ "max_questions_per_request": 10 }))
        .await;
    assert_eq!(ctx.status().await["max_questions_per_request"], 10);
    body["question_count"] = json!(11);
    let hits = ctx.fake.hits();
    let res = ctx.start(body.clone()).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("question_count"),
        Some("Isi antara 1 dan 10")
    );
    assert_eq!(ctx.fake.hits(), hits, "ditolak sebelum memanggil penyedia");

    // Raised above the old ceiling: 31 questions are accepted and produced.
    ctx.connect(json!({ "max_questions_per_request": 50 }))
        .await;
    body["question_count"] = json!(31);
    // Asked in batches of 5: seven answers of five distinct questions.
    ctx.fake.push(relevance("relevant"));
    for batch in 0..7 {
        ctx.fake.push(questions(
            (1..=5).map(|n| question(batch * 5 + n, 4, 0)).collect(),
        ));
    }
    let res = ctx.start(body.clone()).await;
    assert_eq!(res.status, StatusCode::ACCEPTED, "{:?}", res.json);
    let id = res.json.unwrap()["id"].as_str().unwrap().to_owned();
    let done = ctx.finished(&id).await;
    assert_eq!(done["status"], "succeeded");
    assert_eq!(done["produced_count"], 31);
    body["question_count"] = json!(51);
    assert_eq!(
        ctx.start(body).await.status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[tokio::test]
async fn restart_fails_running_rows_and_housekeeping_clears_old_drafts() {
    let ctx = Ctx::connected().await;
    let checking = ctx.insert_generation("relevance_check", 0, None).await;
    let pool = ctx.app.pool();
    let now = OffsetDateTime::now_utc();

    let recovered = boemi_api::services::ai_generation::recover_interrupted(pool, now)
        .await
        .unwrap();
    assert_eq!(recovered, 1);
    let row = ctx.generation(&checking.to_string()).await;
    assert_eq!(row["status"], "failed");
    assert_eq!(row["error_code"], "interrupted");
    assert!(row.get("poll_after_ms").is_none());
    assert_eq!(ctx.status().await["remaining_today"], 50);
    assert_eq!(ctx.status().await["active_generation_id"], Value::Null);
    assert_eq!(ctx.audit_count("ai.generation_finished").await, 1);
    // A second start changes nothing.
    assert_eq!(
        boemi_api::services::ai_generation::recover_interrupted(pool, now)
            .await
            .unwrap(),
        0
    );

    // K8: drafts stay 24 hours, then they are emptied; the row stays.
    let fresh = ctx.insert_generation("succeeded", 0, Some(23)).await;
    let old = ctx.insert_generation("succeeded", 0, Some(25)).await;
    // Hidden from the API at once, even before housekeeping ran.
    assert_eq!(ctx.generation(&old.to_string()).await["drafts"], json!([]));
    assert_eq!(
        ctx.generation(&fresh.to_string()).await["drafts"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let report = boemi_api::services::housekeeping::run(pool, &ctx.app.state().images, now)
        .await
        .unwrap();
    assert_eq!(report.ai_drafts_cleared, 1, "{report:?}");
    assert_eq!(report.ai_confirmations_expired, 0);
    let left: Vec<(Uuid, bool)> = sqlx::query_as(
        "SELECT id, drafts IS NOT NULL FROM ai_generations WHERE status = 'succeeded'",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    assert!(left.contains(&(fresh, true)));
    assert!(left.contains(&(old, false)));
    assert_eq!(
        boemi_api::services::housekeeping::run(pool, &ctx.app.state().images, now)
            .await
            .unwrap()
            .ai_drafts_cleared,
        0
    );
}

#[tokio::test]
async fn ai_status_offers_curriculum_subjects_and_exact_suggestions() {
    let ctx = Ctx::new().await;
    let status = ctx.status().await;
    let subjects = status["subjects"].as_array().unwrap();
    assert_eq!(subjects.len(), 20);
    assert!(subjects.contains(&json!("Ilmu Pengetahuan Alam (IPA)")));
    // "Mapel guru-ai" is not a curriculum subject, and the room has no classes.
    assert_eq!(status["suggested_subject"], Value::Null);
    assert_eq!(status["suggested_grade"], Value::Null);
    assert!(status["quota_resets_at"].is_string());

    let subject = seed_subject(&ctx.app, "IPA").await;
    let class_a = seed_class(&ctx.app, "8A", "2026/2027").await;
    let class_b = seed_class(&ctx.app, "VIII B", "2026/2027").await;
    let class_c = seed_class(&ctx.app, "9A", "2026/2027").await;
    for class in [class_a, class_b, class_c] {
        boemi_test_support::assign(&ctx.app, ctx.teacher.teacher_id, subject, class).await;
    }
    let make = |classes: Vec<Uuid>| {
        ctx.app.send(
            TestRequest::post("/api/v1/teacher/rooms")
                .session(&ctx.teacher.cookie)
                .json(json!({
                    "title": "Ulangan IPA", "subject_id": subject, "duration_minutes": 30,
                    "target_class_ids": classes,
                })),
        )
    };
    let shared = &ctx;
    let status_of = |room: String| async move {
        shared
            .send(
                TestRequest::get(&format!("/api/v1/teacher/rooms/{room}/ai-status"))
                    .session(&shared.teacher.cookie),
            )
            .await
            .json
            .unwrap()
    };
    let res = make(vec![class_a, class_b]).await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let status = status_of(res.str("id").to_owned()).await;
    assert_eq!(status["suggested_subject"], "Ilmu Pengetahuan Alam (IPA)");
    assert_eq!(status["suggested_grade"], 8);

    let res = make(vec![class_a, class_c]).await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let status = status_of(res.str("id").to_owned()).await;
    assert_eq!(
        status["suggested_grade"],
        Value::Null,
        "dua tingkat: guru memilih"
    );
}

#[tokio::test]
async fn running_row_without_a_task_is_failed_instead_of_blocking_the_teacher() {
    let ctx = Ctx::connected().await;
    // A row whose task is gone (panic, unsaved result) and that is older
    // than any run may take.
    let stuck = ctx.insert_generation("generating", 0, None).await;
    sqlx::query(
        "UPDATE ai_generations SET created_at = now() - interval '30 minutes' WHERE id = $1",
    )
    .bind(stuck)
    .execute(ctx.app.pool())
    .await
    .unwrap();
    // A fresh running row is left alone: its task may just be starting.
    let other = teacher_with_assignment(&ctx.app, "guru-lain").await;
    let fresh = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO ai_generations (id, teacher_id, room_id, provider, model, prompt_version,
             status, quota_day)
         SELECT $1, $2, $3, 'anthropic', 'model-a', 'soal-pg-v1', 'relevance_check', quota_day
         FROM ai_generations WHERE id = $4",
    )
    .bind(fresh)
    .bind(other.teacher_id)
    .bind(ctx.room)
    .bind(stuck)
    .execute(ctx.app.pool())
    .await
    .unwrap();

    let row = ctx.generation(&stuck.to_string()).await;
    assert_eq!(row["status"], "failed", "{row}");
    assert_eq!(row["error_code"], "interrupted");
    let status = ctx.status().await;
    assert_eq!(status["active_generation_id"], Value::Null);
    assert_eq!(status["remaining_today"], 50);
    let fresh_status: String =
        sqlx::query_scalar("SELECT status FROM ai_generations WHERE id = $1")
            .bind(fresh)
            .fetch_one(ctx.app.pool())
            .await
            .unwrap();
    assert_eq!(fresh_status, "relevance_check");
    // The teacher can start again.
    ctx.fake.push(relevance("relevant"));
    ctx.fake.push(three_questions());
    assert_eq!(ctx.start(params()).await.status, StatusCode::ACCEPTED);
}

#[tokio::test]
async fn registrations_are_rate_limited_per_teacher() {
    let ctx = Ctx::connected().await;
    // Blocked requests never use quota; without a limit a loop of them
    // would spend the school's tokens.
    let mut limited = None;
    for attempt in 1..=12 {
        ctx.fake.push(relevance("irrelevant"));
        let res = ctx.start(params()).await;
        if res.status == StatusCode::TOO_MANY_REQUESTS {
            assert_eq!(res.code(), Some("RATE_LIMITED"));
            limited = Some(attempt);
            break;
        }
        assert_eq!(res.status, StatusCode::ACCEPTED, "{:?}", res.json);
        ctx.finished(res.str("id")).await;
    }
    assert_eq!(limited, Some(11), "10 pendaftaran per menit per guru");
    assert_eq!(ctx.status().await["remaining_today"], 50);
}

#[tokio::test]
async fn unsaved_drafts_are_offered_again_and_can_be_discarded() {
    let ctx = Ctx::connected().await;
    assert_eq!(ctx.status().await["reviewable_generation_id"], Value::Null);
    let done = ctx
        .run(vec![relevance("relevant"), three_questions()])
        .await;
    let id = done["id"].as_str().unwrap().to_owned();
    // After a reload the editor finds the drafts again (K8).
    assert_eq!(ctx.status().await["reviewable_generation_id"], json!(id));

    // Another teacher cannot discard them.
    let other = teacher_with_assignment(&ctx.app, "guru-lain").await;
    let path = format!("{}/ai-generations/{id}/discard", ctx.base());
    let res = ctx
        .send(TestRequest::post(&path).session(&other.cookie))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    let res = ctx
        .teacher_post(&format!("/ai-generations/{id}/discard"), None)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.str("status"), "succeeded");
    assert_eq!(res.json.as_ref().unwrap()["drafts"], json!([]));
    assert_eq!(ctx.status().await["reviewable_generation_id"], Value::Null);
    // Idempotent, and the quota stays used: the drafts were produced.
    let res = ctx
        .teacher_post(&format!("/ai-generations/{id}/discard"), None)
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(ctx.status().await["remaining_today"], 49);
    assert_eq!(ctx.audit_count("ai.drafts_discarded").await, 1);

    // Saved drafts are no longer offered either.
    let done = ctx
        .run(vec![relevance("relevant"), three_questions()])
        .await;
    let id = done["id"].as_str().unwrap().to_owned();
    let res = ctx
        .teacher_post(
            "/questions/batch",
            Some(json!({ "questions": done["drafts"], "generation_id": id })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED);
    assert_eq!(ctx.status().await["reviewable_generation_id"], Value::Null);
}

// ---------- S20: diagrams on AI drafts (ADR-26, `docs/TRD.md` 6.16) ----------

/// A small diagram. `label` makes the picture (and so its content-hash key)
/// unique: every test shares one image folder.
fn figure(label: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 300"><g fill="none" stroke="#111" stroke-width="3"><polygon points="60,240 340,240 60,60"/></g><text x="200" y="275" font-size="20" text-anchor="middle">{label}</text></svg>"##
    )
}

fn unique(prefix: &str) -> String {
    format!("{prefix} {}", Uuid::now_v7().simple())
}

fn with_figure(mut question: Value, svg: Option<&str>) -> Value {
    question["figure_svg"] = json!(svg);
    question
}

fn figure_params(count: usize) -> Value {
    let mut body = params();
    body["question_count"] = json!(count);
    body["include_figures"] = json!(true);
    body
}

async fn image_rows(ctx: &Ctx, key: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM images WHERE key = $1")
        .bind(key)
        .fetch_one(ctx.app.pool())
        .await
        .unwrap()
}

async fn housekeep(ctx: &Ctx) -> boemi_api::services::housekeeping::HousekeepingReport {
    boemi_api::services::housekeeping::run(
        ctx.app.pool(),
        &ctx.app.state().images,
        OffsetDateTime::now_utc(),
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn figures_need_the_admin_switch_and_the_teacher_choice() {
    let ctx = Ctx::connected().await;
    // Off by default (K10): not offered, and refused when asked for anyway.
    assert_eq!(ctx.status().await["figures_available"], false);
    let config = ctx.admin(Method::GET, "/admin/ai", None).await;
    assert_eq!(config["figures_enabled"], false);
    let res = ctx.start(figure_params(2)).await;
    assert_eq!(
        res.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{:?}",
        res.json
    );
    assert_eq!(
        res.field_message("include_figures"),
        Some("Gambar soal belum diizinkan admin sekolah.")
    );
    assert_eq!(ctx.fake.hits(), 0, "tidak ada token terpakai");

    // The super admin turns it on; the change is audited.
    let before = ctx.audit_count("ai.config_changed").await;
    ctx.connect(json!({ "daily_limit": 50, "figures_enabled": true }))
        .await;
    assert_eq!(ctx.status().await["figures_available"], true);
    assert_eq!(ctx.audit_count("ai.config_changed").await, before + 1);
    let payload: Value = sqlx::query_scalar(
        "SELECT payload FROM audit_logs WHERE action = 'ai.config_changed'
         ORDER BY created_at DESC LIMIT 1",
    )
    .fetch_one(ctx.app.pool())
    .await
    .unwrap();
    assert_eq!(payload["figures_enabled"], true);
    assert!(
        payload["changed"]
            .as_array()
            .unwrap()
            .contains(&json!("figures_enabled")),
        "{payload}"
    );
    // A save that does not mention the switch keeps it (older clients).
    ctx.connect(json!({ "daily_limit": 50 })).await;
    let config = ctx.admin(Method::GET, "/admin/ai", None).await;
    assert_eq!(config["figures_enabled"], true);

    // Without the teacher's choice the prompt and schema carry no figure.
    let done = ctx
        .run(vec![relevance("relevant"), three_questions()])
        .await;
    assert_eq!(done["status"], "succeeded", "{done}");
    assert_eq!(done["params"]["include_figures"], false);
    let sent = message_bodies(&ctx.fake);
    let generate = sent.last().unwrap().to_string();
    assert!(generate.contains("Tanpa gambar, dan tanpa soal yang membutuhkan gambar"));
    assert!(!generate.contains("figure_svg"));
    ctx.fake.forget_seen();

    // With it, the same template carries the figure rule and the field.
    let label = unique("pilihan guru");
    let svg = figure(&label);
    ctx.fake.push(relevance("relevant"));
    ctx.fake.push(questions(vec![
        with_figure(question(1, 4, 0), Some(&svg)),
        with_figure(question(2, 4, 1), None),
    ]));
    let res = ctx.start(figure_params(2)).await;
    assert_eq!(res.status, StatusCode::ACCEPTED, "{:?}", res.json);
    let done = ctx.finished(res.str("id")).await;
    assert_eq!(done["status"], "succeeded", "{done}");
    assert_eq!(done["params"]["include_figures"], true);
    let sent = message_bodies(&ctx.fake);
    let generate = sent.last().unwrap().to_string();
    assert!(generate.contains("figure_svg"));
    assert!(generate.contains("hanya pada soal yang memang membutuhkannya"));
    assert!(generate.contains("Pilihan jawaban selalu berupa teks, tanpa gambar."));
    assert!(!generate.contains("Tanpa gambar, dan tanpa soal"));

    // Switched off again: a request that asks for figures is refused.
    ctx.connect(json!({ "daily_limit": 50, "figures_enabled": false }))
        .await;
    assert_eq!(ctx.status().await["figures_available"], false);
    assert_eq!(
        ctx.start(figure_params(2)).await.status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[tokio::test]
async fn a_diagram_becomes_a_question_image_from_draft_to_student() {
    let ctx = Ctx::connected().await;
    ctx.connect(json!({ "daily_limit": 50, "figures_enabled": true }))
        .await;
    let good = figure(&unique("alas"));
    let script = good.replace("<g ", "<script>alert(1)</script><g ");
    // Passes the allowlist, draws nothing: white on white.
    let blank = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><rect width="50" height="50" fill="white" stroke="none"/></svg>"#;
    ctx.fake.push(relevance("relevant"));
    ctx.fake.push(questions(vec![
        with_figure(question(1, 4, 0), Some(&good)),
        with_figure(question(2, 4, 1), None),
        with_figure(question(3, 4, 2), Some(&script)),
        with_figure(question(4, 4, 3), Some(blank)),
    ]));
    // K12: the two dropped questions are asked for again.
    ctx.fake.push(questions(vec![
        with_figure(question(5, 4, 0), None),
        with_figure(question(6, 4, 0), Some("")),
    ]));
    let res = ctx.start(figure_params(4)).await;
    assert_eq!(res.status, StatusCode::ACCEPTED, "{:?}", res.json);
    let id = res.str("id").to_owned();
    let done = ctx.finished(&id).await;
    assert_eq!(done["status"], "succeeded", "{done}");
    assert_eq!(done["produced_count"], 4);
    assert_eq!(done["discarded_count"], 2);

    // The draft carries a WebP key and signed URLs, never the SVG.
    let text = done.to_string();
    assert!(
        !text.contains("<svg") && !text.contains("figure_svg"),
        "{text}"
    );
    let drafts = done["drafts"].as_array().unwrap().clone();
    let bodies: Vec<&str> = drafts.iter().map(|d| d["body"].as_str().unwrap()).collect();
    assert_eq!(
        bodies,
        [
            "Soal nomor 1",
            "Soal nomor 2",
            "Soal nomor 5",
            "Soal nomor 6"
        ]
    );
    let key = drafts[0]["image_key"].as_str().unwrap().to_owned();
    assert!(
        key.starts_with("questions/") && key.ends_with("/full.webp"),
        "{key}"
    );
    for draft in &drafts[1..] {
        assert!(draft.get("image_key").is_none(), "{draft}");
        assert!(draft.get("image_url").is_none(), "{draft}");
    }
    let stored: Value = sqlx::query_scalar("SELECT drafts FROM ai_generations WHERE id = $1")
        .bind(Uuid::parse_str(&id).unwrap())
        .fetch_one(ctx.app.pool())
        .await
        .unwrap();
    assert!(!stored.to_string().contains("svg"), "{stored}");
    assert_eq!(stored[0]["image_key"], key);
    let (kind, width, height, uploaded_by): (String, i32, i32, Uuid) =
        sqlx::query_as("SELECT kind, width, height, uploaded_by FROM images WHERE key = $1")
            .bind(&key)
            .fetch_one(ctx.app.pool())
            .await
            .unwrap();
    assert_eq!(
        (kind.as_str(), width, height, uploaded_by),
        ("question", 1200, 900, ctx.teacher.teacher_id)
    );

    // Signed like an uploaded picture: 15 minutes, 404 once expired or changed.
    let url = drafts[0]["image_url"].as_str().unwrap().to_owned();
    let thumb_url = drafts[0]["image_thumb_url"].as_str().unwrap();
    assert!(
        url.starts_with(&format!("/api/v1/images/{key}?exp=")),
        "{url}"
    );
    let expires =
        OffsetDateTime::parse(done["image_urls_expire_at"].as_str().unwrap(), &Rfc3339).unwrap();
    let left = expires - OffsetDateTime::now_utc();
    assert!(left > time::Duration::minutes(14) && left <= time::Duration::minutes(15));
    let res = ctx.send(TestRequest::get(&url)).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.headers["content-type"], "image/webp");
    assert_eq!(&res.bytes[..4], b"RIFF");
    assert_eq!(&res.bytes[8..12], b"WEBP");
    assert_eq!(
        ctx.send(TestRequest::get(thumb_url)).await.status,
        StatusCode::OK
    );
    let exp: i64 = url
        .split("exp=")
        .nth(1)
        .unwrap()
        .split('&')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let expired = url.replace(&format!("exp={exp}"), &format!("exp={}", exp - 3_600));
    assert_eq!(
        ctx.send(TestRequest::get(&expired)).await.status,
        StatusCode::NOT_FOUND
    );

    // Another teacher reads neither the drafts nor their picture URLs.
    let other = teacher_with_assignment(&ctx.app, "guru-lain-gambar").await;
    let res = ctx
        .send(
            TestRequest::get(&format!("{}/ai-generations/{id}", ctx.base())).session(&other.cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert!(!String::from_utf8_lossy(&res.bytes).contains("questions/"));

    // A key that is not in `images` refuses the whole batch.
    let item = |draft: &Value| {
        let mut item = json!({ "body": draft["body"], "options": draft["options"] });
        if let Some(image_key) = draft.get("image_key") {
            item["image_key"] = image_key.clone();
        }
        item
    };
    let mut forged = item(&drafts[1]);
    forged["image_key"] = json!("questions/0000/full.webp");
    let res = ctx
        .teacher_post(
            "/questions/batch",
            Some(json!({ "generation_id": id, "questions": [forged] })),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("questions[0].image_key"),
        Some("Gambar tidak ditemukan. Unggah ulang.")
    );
    assert_eq!(ctx.question_count().await, 0);

    // The teacher accepts the drafts: the picture is saved with its question.
    let res = ctx
        .teacher_post(
            "/questions/batch",
            Some(json!({
                "generation_id": id,
                "questions": drafts.iter().map(item).collect::<Vec<_>>(),
            })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let saved = res.json.unwrap()["questions"].as_array().unwrap().clone();
    assert!(saved[0]["image_url"].as_str().unwrap().contains(&key));
    assert_eq!(saved[1]["image_url"], Value::Null);

    // Housekeeping keeps a picture a question uses (K16).
    assert_eq!(housekeep(&ctx).await.ai_figures_deleted, 0);
    assert_eq!(image_rows(&ctx, &key).await, 1);
    assert_eq!(
        ctx.send(TestRequest::get(&url)).await.status,
        StatusCode::OK
    );

    // The student gets it through the exam's own signed URL.
    let code: String = sqlx::query_scalar("SELECT code FROM rooms WHERE id = $1")
        .bind(ctx.room)
        .fetch_one(ctx.app.pool())
        .await
        .unwrap();
    let res = ctx.teacher_post("/activate", None).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    UserBuilder::new(Role::Student)
        .username("siswa.gambar")
        .nisn("0099887766")
        .class_id(ctx.teacher.class_id)
        .insert(&ctx.app)
        .await;
    let student = ctx.app.login("siswa.gambar", DEFAULT_PASSWORD).await;
    let res = ctx
        .send(TestRequest::post(&format!("/api/v1/student/rooms/{code}/attempt")).session(&student))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let exam = res.json.unwrap();
    assert!(!exam.to_string().contains("is_correct"));
    let pictured: Vec<&Value> = exam["questions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|q| q["image_url"].is_string())
        .collect();
    assert_eq!(pictured.len(), 1, "{exam}");
    assert_eq!(pictured[0]["body"], "Soal nomor 1");
    let student_url = pictured[0]["image_url"].as_str().unwrap();
    assert!(student_url.contains(&key));
    let res = ctx.send(TestRequest::get(student_url)).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.headers["content-type"], "image/webp");
}

/// One finished request of two questions, each with its own diagram.
async fn two_figures(ctx: &Ctx, first: usize) -> Value {
    let (a, b) = (figure(&unique("satu")), figure(&unique("dua")));
    ctx.fake.push(relevance("relevant"));
    ctx.fake.push(questions(vec![
        with_figure(question(first, 4, 0), Some(&a)),
        with_figure(question(first + 1, 4, 1), Some(&b)),
    ]));
    let res = ctx.start(figure_params(2)).await;
    assert_eq!(res.status, StatusCode::ACCEPTED, "{:?}", res.json);
    let done = ctx.finished(res.str("id")).await;
    assert_eq!(done["status"], "succeeded", "{done}");
    done
}

#[tokio::test]
async fn unsaved_diagrams_are_deleted_by_housekeeping() {
    let ctx = Ctx::connected().await;
    ctx.connect(json!({ "daily_limit": 50, "figures_enabled": true }))
        .await;
    let keys = |done: &Value| -> Vec<String> {
        done["drafts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| d["image_key"].as_str().unwrap().to_owned())
            .collect()
    };

    // Drafts still waiting for review keep their pictures.
    let first = two_figures(&ctx, 1).await;
    let first_keys = keys(&first);
    assert_eq!(first_keys.len(), 2);
    let first_url = first["drafts"][0]["image_url"].as_str().unwrap().to_owned();
    assert_eq!(housekeep(&ctx).await.ai_figures_deleted, 0);
    assert_eq!(
        ctx.send(TestRequest::get(&first_url)).await.status,
        StatusCode::OK
    );

    // Discarded: both pictures go, rows and files.
    let id = first["id"].as_str().unwrap();
    let res = ctx
        .teacher_post(&format!("/ai-generations/{id}/discard"), None)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(housekeep(&ctx).await.ai_figures_deleted, 2);
    for key in &first_keys {
        assert_eq!(image_rows(&ctx, key).await, 0);
    }
    assert_eq!(
        ctx.send(TestRequest::get(&first_url)).await.status,
        StatusCode::NOT_FOUND
    );
    // Idempotent.
    assert_eq!(housekeep(&ctx).await.ai_figures_deleted, 0);

    // Saved with one picture removed by the teacher ("Hapus gambar"): the
    // removed one goes, the one a question uses stays.
    let second = two_figures(&ctx, 3).await;
    let second_keys = keys(&second);
    let drafts = second["drafts"].as_array().unwrap();
    let res = ctx
        .teacher_post(
            "/questions/batch",
            Some(json!({
                "generation_id": second["id"],
                "questions": [
                    { "body": drafts[0]["body"], "options": drafts[0]["options"],
                      "image_key": drafts[0]["image_key"] },
                    { "body": drafts[1]["body"], "options": drafts[1]["options"] },
                ],
            })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    assert_eq!(housekeep(&ctx).await.ai_figures_deleted, 1);
    assert_eq!(image_rows(&ctx, &second_keys[0]).await, 1);
    assert_eq!(image_rows(&ctx, &second_keys[1]).await, 0);
    let kept_url = second["drafts"][0]["image_url"].as_str().unwrap();
    assert_eq!(
        ctx.send(TestRequest::get(kept_url)).await.status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn a_request_with_figures_gets_a_larger_output_cap() {
    let ctx = Ctx::connected().await;
    ctx.connect(json!({ "daily_limit": 50, "figures_enabled": true }))
        .await;
    ctx.fake.push(relevance("relevant"));
    ctx.fake.push(questions(vec![
        with_figure(question(1, 4, 0), None),
        with_figure(question(2, 4, 1), None),
    ]));
    let res = ctx.start(figure_params(2)).await;
    let done = ctx.finished(res.str("id")).await;
    assert_eq!(done["status"], "succeeded", "{done}");
    // Nobody is forced to draw: questions without a figure are kept as they are.
    assert_eq!(done["produced_count"], 2);
    assert!(done.get("image_urls_expire_at").is_none());
    let sent = message_bodies(&ctx.fake);
    assert_eq!(
        sent.last().unwrap()["max_tokens"],
        generate_max_tokens(2, 4) + 2 * 2_500
    );
}
