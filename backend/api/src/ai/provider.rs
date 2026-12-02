//! Provider adapters (K5): Anthropic native and OpenAI-compatible (OpenAI,
//! Gemini through its compatible endpoint, Custom), plus an in-process fake
//! for E2E (`AI_FAKE_PROVIDER`, development only).
//!
//! S16 only needs the connection test: list the models and probe one model
//! with a minimal request. S18 adds generation to the same trait.
//!
//! The provider's error body is read only to pick a fixed
//! [`ConnectionFailure`]; it is never returned, stored, or logged
//! (`docs/TRD.md` 7).

use std::{future::Future, time::Duration};

use boemi_domain::ai::{
    ConnectionFailure, Provider,
    generation::{FailureClass, classify_failure},
};
use reqwest::{Client, RequestBuilder, StatusCode, header::RETRY_AFTER};
use serde_json::{Value, json};

use super::{
    net::read_limited,
    prompt::{RELEVANCE_SCHEMA_NAME, SchemaDialect, provider_schema},
    secret::ApiKey,
};

pub const ANTHROPIC_BASE_URL: &str = "https://api.anthropic.com";
pub const OPENAI_BASE_URL: &str = "https://api.openai.com/v1";
pub const GEMINI_BASE_URL: &str = "https://generativelanguage.googleapis.com/v1beta/openai";
const ANTHROPIC_VERSION: &str = "2023-06-01";
/// Longest model list returned to the browser.
const MAX_MODELS: usize = 500;
const PROBE_PROMPT: &str = "ping";

pub type ProviderResult<T> = Result<T, ConnectionFailure>;

/// What every provider adapter can do.
pub trait AiProvider {
    /// `Ok(None)`: the provider answered but offers no model list (common for
    /// Custom); the super admin types the model name instead (FR-79).
    fn list_models(&self) -> impl Future<Output = ProviderResult<Option<Vec<String>>>> + Send;

    /// Smallest possible request with `model`, proving key, balance, and
    /// model name together.
    fn probe(&self, model: &str) -> impl Future<Output = ProviderResult<()>> + Send;

    /// One structured-output call (S18): the filled template plus the JSON
    /// schema the answer must follow. The same prompt and schema go to every
    /// adapter (ADR-23); only the wire format differs.
    fn generate(
        &self,
        request: &GenerateRequest<'_>,
    ) -> impl Future<Output = Result<GenerateOutput, GenerateError>> + Send;
}

/// Name of the single tool the Anthropic adapter forces the model to call.
const ANSWER_TOOL: &str = "kirim_jawaban";

/// What one generate or relevance call sends.
#[derive(Debug, Clone, Copy)]
pub struct GenerateRequest<'a> {
    pub model: &'a str,
    /// The filled template; identical for every provider.
    pub prompt: &'a str,
    pub schema_name: &'a str,
    /// The full schema; each adapter sends the dialect its provider accepts.
    pub schema: &'a Value,
    /// Output cap, so one request has a bounded cost.
    pub max_tokens: u32,
    /// Budget of this single HTTP call.
    pub timeout: Duration,
}

/// Tokens the provider reported for one call.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    pub input_tokens: i64,
    pub output_tokens: i64,
}

/// The provider's answer: untrusted text that still has to pass the server's
/// own validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenerateOutput {
    pub text: String,
    pub usage: Usage,
    /// The provider stopped at the output token cap, so the answer is cut off.
    pub truncated: bool,
}

/// Why a generate call produced no answer. Carries no provider text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenerateError {
    /// Worth another try (`docs/TRD.md` 6.14, Coba ulang).
    Transient { retry_after: Option<Duration> },
    /// Key, balance, or model: the configuration needs the super admin.
    Permanent(ConnectionFailure),
    /// The provider refused this request for another reason.
    Rejected,
}

/// Like [`send`], with a per-call timeout and the `Retry-After` header.
/// Transport failures (including a timeout of this call) are transient.
async fn send_timed(
    request: RequestBuilder,
    timeout: Duration,
) -> Result<(StatusCode, Option<Duration>, Vec<u8>), GenerateError> {
    let transient = |err: reqwest::Error| {
        transport_failure(err);
        GenerateError::Transient { retry_after: None }
    };
    let response = request.timeout(timeout).send().await.map_err(transient)?;
    let status = response.status();
    let retry_after = response
        .headers()
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok())
        .map(Duration::from_secs);
    let body = read_limited(response).await.map_err(transient)?;
    Ok((status, retry_after, body))
}

/// Maps a non-success answer of a generate call. Only the status and the
/// chosen class are logged, never the body (`docs/TRD.md` 7).
fn classify_generate(
    status: StatusCode,
    retry_after: Option<Duration>,
    body: &[u8],
) -> GenerateError {
    let text = error_text(body);
    let mentions = |needles: &[&str]| needles.iter().any(|needle| text.contains(needle));
    let billing = mentions(&[
        "insufficient_quota",
        "billing",
        "credit balance",
        "payment",
        "insufficient balance",
        "insufficient funds",
    ]);
    let auth = mentions(&["api key", "api_key", "authentication"]);
    let model = mentions(&[
        "model_not_found",
        "model not found",
        "does not exist",
        "no such model",
    ]);
    // A 404 names the model in its text when the model is what is missing.
    let model = model || (status == StatusCode::NOT_FOUND && text.contains("model"));
    let class = classify_failure(status.as_u16(), billing, auth, model);
    let (error, label) = match class {
        FailureClass::Transient => (GenerateError::Transient { retry_after }, "transient"),
        FailureClass::Permanent(failure) => (GenerateError::Permanent(failure), failure.as_str()),
        FailureClass::Rejected => (GenerateError::Rejected, "rejected"),
    };
    tracing::warn!(
        status = status.as_u16(),
        class = label,
        "provider AI menolak permintaan generate"
    );
    error
}

fn token_count(usage: &Value, field: &str) -> i64 {
    match usage.get(field).and_then(Value::as_i64) {
        Some(tokens) => tokens.max(0),
        None => {
            // Common on Custom endpoints: usage and cost are then under-counted.
            tracing::warn!(field, "jawaban provider AI tidak memuat jumlah token");
            0
        }
    }
}

/// Reads the forced tool call (or plain text) and the usage of an Anthropic
/// Messages answer. A body in another shape yields empty text, which then
/// fails schema validation like any other malformed answer.
fn anthropic_output(body: &[u8]) -> GenerateOutput {
    let value: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    let blocks = value.get("content").and_then(Value::as_array);
    let tool_input = blocks.and_then(|blocks| {
        blocks
            .iter()
            .find(|block| block.get("type").and_then(Value::as_str) == Some("tool_use"))
            .and_then(|block| block.get("input"))
    });
    let text = match tool_input {
        Some(input) => input.to_string(),
        None => blocks
            .map(|blocks| {
                blocks
                    .iter()
                    .filter_map(|block| block.get("text").and_then(Value::as_str))
                    .collect::<String>()
            })
            .unwrap_or_default(),
    };
    let usage = value.get("usage").unwrap_or(&Value::Null);
    GenerateOutput {
        text,
        usage: Usage {
            input_tokens: token_count(usage, "input_tokens"),
            output_tokens: token_count(usage, "output_tokens"),
        },
        truncated: value.get("stop_reason").and_then(Value::as_str) == Some("max_tokens"),
    }
}

/// Reads `choices[0].message.content` and the usage of a chat completion.
fn openai_output(body: &[u8]) -> GenerateOutput {
    let value: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    let text = value
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let usage = value.get("usage").unwrap_or(&Value::Null);
    GenerateOutput {
        text,
        usage: Usage {
            input_tokens: token_count(usage, "prompt_tokens"),
            output_tokens: token_count(usage, "completion_tokens"),
        },
        truncated: value
            .pointer("/choices/0/finish_reason")
            .and_then(Value::as_str)
            == Some("length"),
    }
}

/// How an OpenAI-compatible endpoint is asked for JSON, strongest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JsonMode {
    /// `response_format: json_schema` (structured output).
    Schema,
    /// `response_format: json_object`; the schema is only in the prompt.
    Object,
    /// No `response_format` at all.
    PromptOnly,
}

/// Sends the request and returns status + size-limited body. Transport
/// failures become `timeout` / `unreachable`; only their kind is logged.
async fn send(request: RequestBuilder) -> ProviderResult<(StatusCode, Vec<u8>)> {
    let response = request.send().await.map_err(transport_failure)?;
    let status = response.status();
    let body = read_limited(response).await.map_err(transport_failure)?;
    Ok((status, body))
}

fn transport_failure(err: reqwest::Error) -> ConnectionFailure {
    let failure = if err.is_timeout() {
        ConnectionFailure::Timeout
    } else {
        ConnectionFailure::Unreachable
    };
    tracing::warn!(
        reason = failure.as_str(),
        connect = err.is_connect(),
        redirect = err.is_redirect(),
        "panggilan provider AI gagal di jaringan"
    );
    failure
}

/// Lower-cased `error.type`, `error.code`, `error.message` (or the top-level
/// equivalents) of a provider error body. Used for matching only.
fn error_text(body: &[u8]) -> String {
    let Ok(value) = serde_json::from_slice::<Value>(body) else {
        return String::new();
    };
    let error = value.get("error").unwrap_or(&value);
    ["type", "code", "status", "message"]
        .iter()
        .filter_map(|field| error.get(field))
        .map(|v| match v {
            Value::String(s) => s.to_lowercase(),
            other => other.to_string().to_lowercase(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Maps a non-success provider response to the fixed reason catalogue.
fn classify(status: StatusCode, body: &[u8], probing: bool) -> ConnectionFailure {
    let text = error_text(body);
    let mentions = |needles: &[&str]| needles.iter().any(|needle| text.contains(needle));
    let billing = mentions(&[
        "insufficient_quota",
        "billing",
        "credit balance",
        "quota",
        "payment",
        "insufficient balance",
        "insufficient funds",
    ]);
    let failure = match status.as_u16() {
        402 | 429 => ConnectionFailure::QuotaExceeded,
        400 | 403 | 422 if billing => ConnectionFailure::QuotaExceeded,
        401 | 403 => ConnectionFailure::InvalidKey,
        // Gemini answers a wrong key with 400 "API key not valid".
        400 | 422 if mentions(&["api key", "api_key", "authentication"]) => {
            ConnectionFailure::InvalidKey
        }
        404 if probing => ConnectionFailure::ModelNotFound,
        400 | 422 if probing && mentions(&["model"]) => ConnectionFailure::ModelNotFound,
        _ => ConnectionFailure::Unreachable,
    };
    tracing::warn!(
        status = status.as_u16(),
        reason = failure.as_str(),
        "provider AI menolak permintaan"
    );
    failure
}

/// Extracts `data[].id` (OpenAI and Anthropic share this shape).
fn model_ids(body: &[u8]) -> Option<Vec<String>> {
    let value: Value = serde_json::from_slice(body).ok()?;
    let data = value.get("data")?.as_array()?;
    let mut ids: Vec<String> = data
        .iter()
        .filter_map(|item| item.get("id")?.as_str())
        // Gemini prefixes ids with `models/`.
        .map(|id| id.trim_start_matches("models/").to_owned())
        .filter(|id| !id.is_empty() && is_text_model(id))
        .collect();
    ids.sort();
    ids.dedup();
    ids.truncate(MAX_MODELS);
    Some(ids)
}

/// Drops models that obviously cannot write questions (embeddings, audio,
/// images). Unknown names are kept: a wrong guess must not hide a usable model.
fn is_text_model(id: &str) -> bool {
    const NOT_TEXT: [&str; 12] = [
        "embed",
        "whisper",
        "tts",
        "dall-e",
        "image",
        "audio",
        "moderation",
        "realtime",
        "transcribe",
        "imagen",
        "veo",
        "aqa",
    ];
    let lower = id.to_lowercase();
    !NOT_TEXT.iter().any(|marker| lower.contains(marker))
}

/// Anthropic Messages API (`x-api-key` + `anthropic-version`).
#[derive(Debug, Clone)]
pub struct AnthropicProvider {
    client: Client,
    base_url: String,
    key: ApiKey,
}

impl AnthropicProvider {
    fn request(&self, builder: RequestBuilder) -> RequestBuilder {
        builder
            .header("x-api-key", self.key.expose())
            .header("anthropic-version", ANTHROPIC_VERSION)
    }
}

impl AiProvider for AnthropicProvider {
    async fn list_models(&self) -> ProviderResult<Option<Vec<String>>> {
        let url = format!("{}/v1/models?limit=1000", self.base_url);
        let (status, body) = send(self.request(self.client.get(url))).await?;
        if !status.is_success() {
            return Err(classify(status, &body, false));
        }
        model_ids(&body)
            .map(Some)
            .ok_or(ConnectionFailure::Unreachable)
    }

    async fn probe(&self, model: &str) -> ProviderResult<()> {
        let url = format!("{}/v1/messages", self.base_url);
        let payload = json!({
            "model": model,
            "max_tokens": 1,
            "messages": [{ "role": "user", "content": PROBE_PROMPT }],
        });
        let request = self
            .request(self.client.post(url))
            .header("content-type", "application/json")
            .body(payload.to_string());
        let (status, body) = send(request).await?;
        if status.is_success() {
            Ok(())
        } else {
            Err(classify(status, &body, true))
        }
    }

    /// Structured output through one tool the model is forced to call: its
    /// `input_schema` is the output schema (`docs/TRD.md` 6.14, layer 1).
    async fn generate(
        &self,
        request: &GenerateRequest<'_>,
    ) -> Result<GenerateOutput, GenerateError> {
        let url = format!("{}/v1/messages", self.base_url);
        let payload = json!({
            "model": request.model,
            "max_tokens": request.max_tokens,
            "messages": [{ "role": "user", "content": request.prompt }],
            "tools": [{
                "name": ANSWER_TOOL,
                "description": "Kirim jawaban dalam bentuk terstruktur.",
                "input_schema": provider_schema(request.schema, SchemaDialect::Full),
            }],
            "tool_choice": { "type": "tool", "name": ANSWER_TOOL },
        });
        let builder = self
            .request(self.client.post(url))
            .header("content-type", "application/json")
            .body(payload.to_string());
        let (status, retry_after, body) = send_timed(builder, request.timeout).await?;
        if status.is_success() {
            Ok(anthropic_output(&body))
        } else {
            Err(classify_generate(status, retry_after, &body))
        }
    }
}

/// `/models` and `/chat/completions` with a bearer key.
#[derive(Debug, Clone)]
pub struct OpenAiCompatProvider {
    client: Client,
    base_url: String,
    key: ApiKey,
    /// Custom endpoints may have no `/models`; built-in ones always do.
    model_list_optional: bool,
}

impl OpenAiCompatProvider {
    async fn chat(&self, model: &str, limit_tokens: bool) -> ProviderResult<(StatusCode, Vec<u8>)> {
        let mut payload = json!({
            "model": model,
            "messages": [{ "role": "user", "content": PROBE_PROMPT }],
        });
        if limit_tokens {
            payload["max_tokens"] = json!(1);
        }
        let request = self
            .client
            .post(format!("{}/chat/completions", self.base_url))
            .bearer_auth(self.key.expose())
            .header("content-type", "application/json")
            .body(payload.to_string());
        send(request).await
    }
}

impl AiProvider for OpenAiCompatProvider {
    async fn list_models(&self) -> ProviderResult<Option<Vec<String>>> {
        let request = self
            .client
            .get(format!("{}/models", self.base_url))
            .bearer_auth(self.key.expose());
        let (status, body) = send(request).await?;
        if status.is_success() {
            return match model_ids(&body) {
                Some(ids) if ids.is_empty() && self.model_list_optional => Ok(None),
                Some(ids) => Ok(Some(ids)),
                None => Err(ConnectionFailure::NotOpenaiCompatible),
            };
        }
        if self.model_list_optional && matches!(status.as_u16(), 404 | 405 | 501) {
            return Ok(None);
        }
        Err(classify(status, &body, false))
    }

    async fn probe(&self, model: &str) -> ProviderResult<()> {
        let (mut status, mut body) = self.chat(model, true).await?;
        // Some models reject `max_tokens`; ask again without a token cap
        // before deciding the request itself is wrong.
        if status == StatusCode::BAD_REQUEST
            && classify(status, &body, false) == ConnectionFailure::Unreachable
        {
            (status, body) = self.chat(model, false).await?;
        }
        if status.is_success() {
            let has_choices = serde_json::from_slice::<Value>(&body)
                .ok()
                .is_some_and(|v| v.get("choices").is_some_and(Value::is_array));
            return if has_choices {
                Ok(())
            } else {
                Err(ConnectionFailure::NotOpenaiCompatible)
            };
        }
        // A non-JSON 404 means the path itself does not exist.
        if status == StatusCode::NOT_FOUND && serde_json::from_slice::<Value>(&body).is_err() {
            return Err(ConnectionFailure::NotOpenaiCompatible);
        }
        Err(classify(status, &body, true))
    }

    /// `response_format: json_schema` first. An endpoint that answers 400
    /// without a known cause gets the same prompt again with a weaker JSON
    /// mode (the schema is always in the prompt too), or with the newer
    /// name of the token cap. Whatever comes back is validated by the server.
    async fn generate(
        &self,
        request: &GenerateRequest<'_>,
    ) -> Result<GenerateOutput, GenerateError> {
        /// json_schema → other token field → json_object → prompt only.
        const MAX_ADJUSTMENTS: usize = 3;
        let url = format!("{}/chat/completions", self.base_url);
        let mut mode = JsonMode::Schema;
        let mut token_field = "max_tokens";
        let mut adjustments = 0;
        loop {
            let mut payload = json!({
                "model": request.model,
                "messages": [{ "role": "user", "content": request.prompt }],
            });
            payload[token_field] = json!(request.max_tokens);
            match mode {
                JsonMode::Schema => {
                    payload["response_format"] = json!({
                        "type": "json_schema",
                        "json_schema": {
                            "name": request.schema_name,
                            "strict": true,
                            "schema": provider_schema(request.schema, SchemaDialect::Structural),
                        },
                    });
                }
                JsonMode::Object => {
                    payload["response_format"] = json!({ "type": "json_object" });
                }
                JsonMode::PromptOnly => {}
            }
            let builder = self
                .client
                .post(&url)
                .bearer_auth(self.key.expose())
                .header("content-type", "application/json")
                .body(payload.to_string());
            let (status, retry_after, body) = send_timed(builder, request.timeout).await?;
            if status.is_success() {
                return Ok(openai_output(&body));
            }
            let error = classify_generate(status, retry_after, &body);
            if error != GenerateError::Rejected
                || status != StatusCode::BAD_REQUEST
                || adjustments >= MAX_ADJUSTMENTS
            {
                return Err(error);
            }
            adjustments += 1;
            if token_field == "max_tokens" && error_text(&body).contains("max_tokens") {
                token_field = "max_completion_tokens";
            } else {
                mode = match mode {
                    JsonMode::Schema => JsonMode::Object,
                    JsonMode::Object => JsonMode::PromptOnly,
                    JsonMode::PromptOnly => return Err(error),
                };
            }
        }
    }
}

/// In-process fake for E2E and local development. Behaviour is chosen by
/// marker words in the key, endpoint, or model so a browser test can reach
/// every outcome without a network.
#[derive(Debug, Clone)]
pub struct FakeProvider {
    provider: Provider,
    base_url: Option<String>,
    key: ApiKey,
}

pub const FAKE_MODELS: [&str; 2] = ["tiruan-cepat", "tiruan-pintar"];

impl FakeProvider {
    fn key_failure(&self) -> Option<ConnectionFailure> {
        let key = self.key.expose();
        let endpoint = self.base_url.as_deref().unwrap_or("");
        if key.contains("salah") {
            Some(ConnectionFailure::InvalidKey)
        } else if key.contains("saldo") {
            Some(ConnectionFailure::QuotaExceeded)
        } else if key.contains("lambat") {
            Some(ConnectionFailure::Timeout)
        } else if endpoint.contains("format") {
            Some(ConnectionFailure::NotOpenaiCompatible)
        } else {
            None
        }
    }
}

impl AiProvider for FakeProvider {
    async fn list_models(&self) -> ProviderResult<Option<Vec<String>>> {
        if let Some(failure) = self.key_failure() {
            return Err(failure);
        }
        Ok(match self.provider {
            Provider::Custom => None,
            _ => Some(FAKE_MODELS.iter().map(|m| (*m).to_owned()).collect()),
        })
    }

    async fn probe(&self, model: &str) -> ProviderResult<()> {
        if let Some(failure) = self.key_failure() {
            return Err(failure);
        }
        if model.contains("tidak-ada") {
            return Err(ConnectionFailure::ModelNotFound);
        }
        Ok(())
    }

    /// Canned answers chosen by marker words in the topic, so a browser test
    /// reaches every screen: `tidak relevan`, `sebagian` (relevance verdict),
    /// `lambat` (slow), `gagal` (provider refuses), `rusak` (not JSON).
    async fn generate(
        &self,
        request: &GenerateRequest<'_>,
    ) -> Result<GenerateOutput, GenerateError> {
        if let Some(failure) = self.key_failure() {
            return Err(GenerateError::Permanent(failure));
        }
        let topic = request
            .prompt
            .split_once("<<<")
            .and_then(|(_, rest)| rest.split_once(">>>"))
            .map_or("", |(topic, _)| topic)
            .to_lowercase();
        let usage = Usage {
            input_tokens: i64::try_from(request.prompt.len() / 4).unwrap_or(0),
            output_tokens: 120,
        };
        if request.schema_name == RELEVANCE_SCHEMA_NAME {
            let (verdict, reason) = if topic.contains("tidak relevan") {
                (
                    "irrelevant",
                    "Topik ini bukan materi mata pelajaran yang dipilih.",
                )
            } else if topic.contains("sebagian") {
                ("partial", "Sebagian topik ini adalah materi kelas lain.")
            } else {
                ("relevant", "Topik sesuai dengan kelas dan mata pelajaran.")
            };
            let suggestions: &[&str] = if verdict == "relevant" {
                &[]
            } else {
                &["Topik contoh pertama", "Topik contoh kedua"]
            };
            let text = json!({ "verdict": verdict, "reason": reason, "suggestions": suggestions });
            return Ok(GenerateOutput {
                text: text.to_string(),
                usage,
                truncated: false,
            });
        }
        if topic.contains("lambat") {
            tokio::time::sleep(Duration::from_secs(5).min(request.timeout)).await;
        }
        if topic.contains("gagal") {
            return Err(GenerateError::Rejected);
        }
        if topic.contains("rusak") {
            return Ok(GenerateOutput {
                text: "Maaf, saya tidak bisa menjawab dalam JSON.".to_owned(),
                usage,
                truncated: false,
            });
        }
        // "Buat {n} soal …" opens the generate template.
        let question_count = request
            .prompt
            .split_whitespace()
            .find_map(|word| word.parse::<usize>().ok())
            .unwrap_or(1);
        let option_count = request
            .schema
            .pointer("/properties/questions/items/properties/options/minItems")
            .and_then(Value::as_u64)
            .unwrap_or(4);
        let questions: Vec<Value> = (1..=question_count)
            .map(|number| {
                let options: Vec<String> = (1..=option_count)
                    .map(|option| format!("Pilihan {option} untuk soal {number}"))
                    .collect();
                json!({
                    "text": format!("Soal contoh nomor {number} (provider tiruan)."),
                    "options": options,
                    "answer_index": 0,
                })
            })
            .collect();
        Ok(GenerateOutput {
            text: json!({ "questions": questions }).to_string(),
            usage: Usage {
                output_tokens: i64::try_from(question_count * 60).unwrap_or(0),
                ..usage
            },
            truncated: false,
        })
    }
}

/// The adapter chosen for one configuration.
#[derive(Debug, Clone)]
pub enum AnyProvider {
    Anthropic(AnthropicProvider),
    OpenAiCompat(OpenAiCompatProvider),
    Fake(FakeProvider),
}

/// Where calls go instead of the real provider.
#[derive(Debug, Clone)]
pub enum Routing {
    /// Production: the provider's own URL, or the validated Custom endpoint.
    Real,
    /// Tests: every provider is served by one fake server on `127.0.0.1`.
    Override(String),
    /// `AI_FAKE_PROVIDER`: no network at all.
    Fake,
}

impl AnyProvider {
    pub fn new(
        client: Client,
        routing: &Routing,
        provider: Provider,
        base_url: Option<&str>,
        key: ApiKey,
    ) -> Self {
        let target = match routing {
            Routing::Fake => {
                return Self::Fake(FakeProvider {
                    provider,
                    base_url: base_url.map(str::to_owned),
                    key,
                });
            }
            Routing::Override(url) => Some(url.trim_end_matches('/').to_owned()),
            Routing::Real => None,
        };
        match provider {
            Provider::Anthropic => Self::Anthropic(AnthropicProvider {
                client,
                base_url: target.unwrap_or_else(|| ANTHROPIC_BASE_URL.to_owned()),
                key,
            }),
            Provider::Openai | Provider::Gemini | Provider::Custom => {
                let default = match provider {
                    Provider::Openai => OPENAI_BASE_URL,
                    Provider::Gemini => GEMINI_BASE_URL,
                    _ => base_url.unwrap_or(""),
                };
                Self::OpenAiCompat(OpenAiCompatProvider {
                    client,
                    base_url: target.unwrap_or_else(|| default.to_owned()),
                    key,
                    model_list_optional: provider == Provider::Custom,
                })
            }
        }
    }
}

impl AiProvider for AnyProvider {
    async fn list_models(&self) -> ProviderResult<Option<Vec<String>>> {
        match self {
            Self::Anthropic(p) => p.list_models().await,
            Self::OpenAiCompat(p) => p.list_models().await,
            Self::Fake(p) => p.list_models().await,
        }
    }

    async fn probe(&self, model: &str) -> ProviderResult<()> {
        match self {
            Self::Anthropic(p) => p.probe(model).await,
            Self::OpenAiCompat(p) => p.probe(model).await,
            Self::Fake(p) => p.probe(model).await,
        }
    }

    async fn generate(
        &self,
        request: &GenerateRequest<'_>,
    ) -> Result<GenerateOutput, GenerateError> {
        match self {
            Self::Anthropic(p) => p.generate(request).await,
            Self::OpenAiCompat(p) => p.generate(request).await,
            Self::Fake(p) => p.generate(request).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(code: u16) -> StatusCode {
        StatusCode::from_u16(code).unwrap()
    }

    #[test]
    fn classifies_key_balance_and_model_errors() {
        use ConnectionFailure::*;
        let cases: [(u16, &str, bool, ConnectionFailure); 12] = [
            (
                401,
                r#"{"error":{"type":"authentication_error","message":"invalid x-api-key"}}"#,
                false,
                InvalidKey,
            ),
            (
                403,
                r#"{"error":{"type":"permission_error"}}"#,
                false,
                InvalidKey,
            ),
            (
                402,
                r#"{"error":{"type":"billing_error"}}"#,
                false,
                QuotaExceeded,
            ),
            (
                429,
                r#"{"error":{"code":"insufficient_quota","message":"You exceeded your current quota"}}"#,
                true,
                QuotaExceeded,
            ),
            (
                400,
                r#"{"error":{"type":"invalid_request_error","message":"Your credit balance is too low"}}"#,
                true,
                QuotaExceeded,
            ),
            (
                403,
                r#"{"error":{"message":"billing hard limit reached"}}"#,
                false,
                QuotaExceeded,
            ),
            (
                400,
                r#"{"error":{"message":"API key not valid. Please pass a valid API key."}}"#,
                false,
                InvalidKey,
            ),
            (
                404,
                r#"{"error":{"type":"not_found_error","message":"model: x"}}"#,
                true,
                ModelNotFound,
            ),
            (
                400,
                r#"{"error":{"code":"model_not_found","message":"The model does not exist"}}"#,
                true,
                ModelNotFound,
            ),
            (404, "", false, Unreachable),
            (500, r#"{"error":{"type":"api_error"}}"#, true, Unreachable),
            (503, "<html>bad gateway</html>", false, Unreachable),
        ];
        for (code, body, probing, expected) in cases {
            assert_eq!(
                classify(status(code), body.as_bytes(), probing),
                expected,
                "{code} {body}"
            );
        }
    }

    #[test]
    fn model_ids_are_sorted_deduplicated_and_text_only() {
        let body = br#"{"data":[
            {"id":"gpt-b"},{"id":"gpt-a"},{"id":"gpt-a"},
            {"id":"text-embedding-3-small"},{"id":"whisper-1"},
            {"id":"models/gemini-x"},{"id":""},{"nope":1}
        ]}"#;
        assert_eq!(
            model_ids(body).unwrap(),
            vec![
                "gemini-x".to_owned(),
                "gpt-a".to_owned(),
                "gpt-b".to_owned()
            ]
        );
    }

    #[test]
    fn model_ids_rejects_other_shapes() {
        assert!(model_ids(b"<html></html>").is_none());
        assert!(model_ids(br#"{"models":[]}"#).is_none());
        assert!(model_ids(br#"{"data":"x"}"#).is_none());
    }

    #[tokio::test]
    async fn fake_provider_reaches_every_outcome_by_marker() {
        let make = |provider, base: Option<&str>, key: &str| {
            AnyProvider::new(
                Client::new(),
                &Routing::Fake,
                provider,
                base,
                ApiKey::new(key).unwrap(),
            )
        };
        let ok = make(Provider::Anthropic, None, "kunci-tiruan-benar");
        assert_eq!(
            ok.list_models().await.unwrap().unwrap().len(),
            FAKE_MODELS.len()
        );
        assert!(ok.probe("tiruan-cepat").await.is_ok());
        assert_eq!(
            ok.probe("model-tidak-ada").await,
            Err(ConnectionFailure::ModelNotFound)
        );
        let custom = make(
            Provider::Custom,
            Some("https://ai.contoh.com/v1"),
            "kunci-tiruan",
        );
        assert_eq!(custom.list_models().await, Ok(None));
        for (key, base, expected) in [
            ("kunci-salah", None, ConnectionFailure::InvalidKey),
            ("kunci-saldo", None, ConnectionFailure::QuotaExceeded),
            ("kunci-lambat", None, ConnectionFailure::Timeout),
            (
                "kunci",
                Some("https://format.contoh.com/v1"),
                ConnectionFailure::NotOpenaiCompatible,
            ),
        ] {
            let p = make(Provider::Custom, base, key);
            assert_eq!(p.list_models().await, Err(expected));
        }
    }
}
