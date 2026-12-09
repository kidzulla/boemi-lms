//! Fake AI provider for integration tests (S16): a local HTTP server that
//! speaks just enough of the Anthropic and OpenAI-compatible APIs. CI never
//! calls a paid API (`docs/TRD.md` 6.14).
//!
//! The app reaches it through `Config::ai_base_url_override`, a field only
//! tests fill; one fake serves every provider:
//! Anthropic → `/v1/models`, `/v1/messages`; OpenAI-compatible → `/models`,
//! `/chat/completions`.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode, Uri, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use boemi_api::{AppState, build_router};
use serde_json::{Value, json};

use crate::TestApp;

/// What one endpoint answers.
#[derive(Debug, Clone)]
pub enum Reply {
    Json(u16, Value),
    /// Raw body with `text/html`, for "not an OpenAI-compatible endpoint".
    Html(u16, &'static str),
    /// Waits before answering: a slow provider (S18).
    Delayed(Duration, Box<Reply>),
}

impl Reply {
    pub fn ok(body: Value) -> Self {
        Self::Json(200, body)
    }

    /// A provider-style error; `message` stands in for text that must never
    /// reach the browser.
    pub fn error(status: u16, kind: &str, message: &str) -> Self {
        Self::Json(
            status,
            json!({ "error": { "type": kind, "code": kind, "message": message } }),
        )
    }

    /// An Anthropic Messages answer whose structured output
    /// (`output_config.format`) is `input`, with the token usage the adapter
    /// must record (S18). An empty `thinking` block comes first, as on models
    /// whose thinking is always on.
    pub fn tool(input: Value, input_tokens: i64, output_tokens: i64) -> Self {
        Self::ok(json!({
            "content": [
                { "type": "thinking", "thinking": "", "signature": "uji" },
                { "type": "text", "text": input.to_string() },
            ],
            "stop_reason": "end_turn",
            "usage": { "input_tokens": input_tokens, "output_tokens": output_tokens },
        }))
    }

    /// An Anthropic answer that is plain text instead of the tool call.
    pub fn text(text: &str) -> Self {
        Self::ok(json!({
            "content": [{ "type": "text", "text": text }],
            "usage": { "input_tokens": 10, "output_tokens": 5 },
        }))
    }

    /// A chat completion (OpenAI-compatible) whose message content is `content`.
    pub fn chat(content: &str, prompt_tokens: i64, completion_tokens: i64) -> Self {
        Self::ok(json!({
            "choices": [{ "message": { "content": content } }],
            "usage": { "prompt_tokens": prompt_tokens, "completion_tokens": completion_tokens },
        }))
    }

    pub fn delayed(self, delay: Duration) -> Self {
        Self::Delayed(delay, Box::new(self))
    }
}

#[derive(Debug, Clone)]
pub struct Behaviour {
    pub models: Reply,
    /// `POST /chat/completions` (OpenAI-compatible probe).
    pub chat: Reply,
    /// `POST /v1/messages` (Anthropic probe).
    pub messages: Reply,
    /// Sleep before every answer, to exercise the timeout.
    pub delay: Duration,
    /// A generation call whose body contains any of these strings is
    /// answered `400 invalid_request_error`, like a model that refuses that
    /// request shape (e.g. `"output_config"`: structured output refused).
    /// Checked before the script, so refused calls leave it untouched.
    pub refuse: Vec<&'static str>,
}

pub const DEFAULT_MODELS: [&str; 2] = ["model-a", "model-b"];

impl Default for Behaviour {
    fn default() -> Self {
        let models: Vec<Value> = DEFAULT_MODELS
            .iter()
            .map(|id| json!({ "id": id }))
            .collect();
        Self {
            models: Reply::ok(json!({ "data": models })),
            chat: Reply::ok(json!({ "choices": [{ "message": { "content": "pong" } }] })),
            messages: Reply::ok(json!({ "content": [{ "type": "text", "text": "pong" }] })),
            delay: Duration::ZERO,
            refuse: Vec::new(),
        }
    }
}

/// One request the fake received.
#[derive(Debug, Clone)]
pub struct Seen {
    pub path: String,
    /// From `x-api-key` or `Authorization: Bearer`.
    pub api_key: Option<String>,
    pub body: String,
}

#[derive(Clone, Default)]
struct Shared {
    behaviour: Arc<Mutex<Behaviour>>,
    seen: Arc<Mutex<Vec<Seen>>>,
    /// Answers for the next generation calls, in order (S18).
    script: Arc<Mutex<VecDeque<Reply>>>,
}

#[derive(Clone)]
pub struct FakeAi {
    pub url: String,
    shared: Shared,
}

#[derive(Clone, Copy)]
enum Endpoint {
    Models,
    Chat,
    Messages,
}

async fn answer(
    shared: Shared,
    endpoint: Endpoint,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let api_key = headers
        .get("x-api-key")
        .or_else(|| headers.get(header::AUTHORIZATION))
        .and_then(|v| v.to_str().ok())
        .map(|v| v.trim_start_matches("Bearer ").to_owned());
    shared.seen.lock().unwrap().push(Seen {
        path: uri.path().to_owned(),
        api_key,
        body: String::from_utf8_lossy(&body).into_owned(),
    });
    let behaviour = shared.behaviour.lock().unwrap().clone();
    if !behaviour.delay.is_zero() {
        tokio::time::sleep(behaviour.delay).await;
    }
    let text = String::from_utf8_lossy(&body);
    let refused = !matches!(endpoint, Endpoint::Models)
        && behaviour.refuse.iter().any(|marker| text.contains(marker));
    if refused {
        let error = json!({ "error": {
            "type": "invalid_request_error",
            "message": "bentuk permintaan ini tidak didukung model",
        } });
        return (
            StatusCode::BAD_REQUEST,
            [(header::CONTENT_TYPE, "application/json")],
            error.to_string(),
        )
            .into_response();
    }
    // Scripted answers go to generation calls first; the model list keeps
    // its fixed answer so a connection test never eats the script.
    let scripted = match endpoint {
        Endpoint::Models => None,
        Endpoint::Chat | Endpoint::Messages => shared.script.lock().unwrap().pop_front(),
    };
    let mut reply = scripted.unwrap_or(match endpoint {
        Endpoint::Models => behaviour.models,
        Endpoint::Chat => behaviour.chat,
        Endpoint::Messages => behaviour.messages,
    });
    while let Reply::Delayed(delay, inner) = reply {
        tokio::time::sleep(delay).await;
        reply = *inner;
    }
    match reply {
        Reply::Delayed(..) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        Reply::Json(status, value) => (
            StatusCode::from_u16(status).unwrap(),
            [(header::CONTENT_TYPE, "application/json")],
            value.to_string(),
        )
            .into_response(),
        Reply::Html(status, text) => (
            StatusCode::from_u16(status).unwrap(),
            [(header::CONTENT_TYPE, "text/html")],
            text,
        )
            .into_response(),
    }
}

macro_rules! handler {
    ($endpoint:expr) => {
        |State(shared): State<Shared>, uri: Uri, headers: HeaderMap, body: Bytes| async move {
            answer(shared, $endpoint, uri, headers, body).await
        }
    };
}

impl FakeAi {
    pub async fn spawn() -> Self {
        let shared = Shared::default();
        let router = Router::new()
            .route("/v1/models", get(handler!(Endpoint::Models)))
            .route("/models", get(handler!(Endpoint::Models)))
            .route("/v1/messages", post(handler!(Endpoint::Messages)))
            .route("/chat/completions", post(handler!(Endpoint::Chat)))
            .with_state(shared.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        Self {
            url: format!("http://{addr}"),
            shared,
        }
    }

    /// Changes what the fake answers from now on.
    pub fn set(&self, change: impl FnOnce(&mut Behaviour)) {
        change(&mut self.shared.behaviour.lock().unwrap());
    }

    pub fn reset(&self) {
        *self.shared.behaviour.lock().unwrap() = Behaviour::default();
        self.shared.script.lock().unwrap().clear();
    }

    /// Queues the answer to the next generation call (`/v1/messages` or
    /// `/chat/completions`). With an empty queue the fixed behaviour answers.
    pub fn push(&self, reply: Reply) {
        self.shared.script.lock().unwrap().push_back(reply);
    }

    /// Scripted answers nobody asked for yet.
    pub fn pending(&self) -> usize {
        self.shared.script.lock().unwrap().len()
    }

    pub fn forget_seen(&self) {
        self.shared.seen.lock().unwrap().clear();
    }

    pub fn seen(&self) -> Vec<Seen> {
        self.shared.seen.lock().unwrap().clone()
    }

    pub fn hits(&self) -> usize {
        self.shared.seen.lock().unwrap().len()
    }
}

/// An address nothing listens on (connection refused).
pub fn dead_url() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    format!("http://{addr}")
}

/// A router of the same app whose provider calls go to `base_url`.
/// `secret` replaces `AI_SECRET_KEY` (`None` = empty in `.env`).
pub fn router_with_ai(app: &TestApp, base_url: &str, secret: Option<&str>) -> (Router, AppState) {
    router_with_ai_config(app, base_url, secret, |_| {})
}

/// Like [`router_with_ai`], with further configuration changes (e.g. a
/// short `ai_timeout_seconds` or a small `room_max_questions`).
pub fn router_with_ai_config(
    app: &TestApp,
    base_url: &str,
    secret: Option<&str>,
    change: impl FnOnce(&mut boemi_infra::Config),
) -> (Router, AppState) {
    let mut config = app.config().clone();
    config.ai_base_url_override = Some(base_url.to_owned());
    config.ai_secret_key = secret.map(str::to_owned);
    change(&mut config);
    let state = AppState::new(app.pool().clone(), config).expect("state aplikasi gagal dibuat");
    (build_router(state.clone()), state)
}
