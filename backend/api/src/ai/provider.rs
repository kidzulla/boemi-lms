//! Provider adapters (K5): Anthropic native and OpenAI-compatible (OpenAI,
//! Gemini through its compatible endpoint, Custom), plus an in-process fake
//! for E2E (`AI_FAKE_PROVIDER`, development only).
//!
//! Every adapter negotiates the request shape instead of keeping a list of
//! model names: it tries the strongest [`OutputMode`] first (structured
//! output) and steps down one rung whenever the provider answers `400`
//! without a known cause (key, balance, model). The prompt always carries
//! the schema too, and the server validates every answer, so a weaker mode
//! only loses a guarantee, never correctness. Only required parameters are
//! sent: no sampling settings, no `thinking`, no assistant prefill.
//!
//! The connection test runs the same ladder with a tiny schema, so a model
//! that passes the test can generate (`docs/TRD.md` 6.14).
//!
//! The provider's error body is read to pick a fixed [`ConnectionFailure`]
//! and is never returned or stored. Only its `error.type` and a shortened
//! `error.message` reach the log, with the API key and anything shaped like
//! a key masked (`docs/TRD.md` 7); the raw body is never logged.

use std::{
    future::Future,
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

use boemi_domain::ai::{
    ConnectionFailure, Provider,
    generation::{FailureClass, MIN_TOKEN_CAP, classify_failure},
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
/// Structured output (`output_config.format`) needs no newer version or beta
/// header than this one.
const ANTHROPIC_VERSION: &str = "2023-06-01";
/// Longest model list returned to the browser.
const MAX_MODELS: usize = 500;
/// The connection test is a tiny generate call: this prompt, this schema.
const PROBE_PROMPT: &str = "Balas hanya dengan JSON berikut, tanpa teks lain: {\"ok\": true}\n\
                            Skema JSON: {\"type\":\"object\",\"properties\":{\"ok\":{\"type\":\"boolean\"}},\
                            \"required\":[\"ok\"],\"additionalProperties\":false}";
const PROBE_SCHEMA_NAME: &str = "uji-koneksi";
/// Output cap of the probe. Thinking may be always on, so a cap of 1 is not
/// guaranteed to be accepted; a cut-off answer still proves the shape.
const PROBE_MAX_TOKENS: u32 = 16;
/// Longest provider `error.message` written to the log.
const MAX_LOGGED_MESSAGE: usize = 300;
/// Name of the tool the tool rungs of the Anthropic ladder offer.
const ANSWER_TOOL: &str = "kirim_jawaban";
/// Wire-format description of that tool. The prompt itself stays the one
/// versioned template (ADR-23); only the tool definition says to call it.
const ANSWER_TOOL_DESCRIPTION: &str =
    "Kirim jawaban dalam bentuk terstruktur. Selalu panggil tool ini untuk menjawab.";

pub type ProviderResult<T> = Result<T, ConnectionFailure>;

/// What every provider adapter can do.
pub trait AiProvider {
    /// `Ok(None)`: the provider answered but offers no model list (common for
    /// Custom); the super admin types the model name instead (FR-79).
    fn list_models(&self) -> impl Future<Output = ProviderResult<Option<Vec<String>>>> + Send;

    /// A tiny generate call with `model`, through the same ladder as
    /// [`Self::generate`]: proves key, balance, model name, and a request
    /// shape together, and returns that shape.
    fn probe(&self, model: &str) -> impl Future<Output = ProviderResult<OutputMode>> + Send;

    /// One structured-output call (S18): the filled template plus the JSON
    /// schema the answer must follow. The same prompt and schema go to every
    /// adapter (ADR-23); only the wire format differs. Starts at
    /// `request.mode` when it is known, and reports the mode that answered.
    fn generate(
        &self,
        request: &GenerateRequest<'_>,
    ) -> impl Future<Output = Result<GenerateOutput, GenerateError>> + Send;
}

/// How `max_tokens` is named on an OpenAI-compatible endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenField {
    MaxTokens,
    /// OpenAI reasoning models and newer chat models.
    MaxCompletionTokens,
}

impl TokenField {
    const fn name(self) -> &'static str {
        match self {
            Self::MaxTokens => "max_tokens",
            Self::MaxCompletionTokens => "max_completion_tokens",
        }
    }
}

/// One request shape. Stored as its label in `ai_config.verified_mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputMode {
    /// `output_config.format` with the JSON schema.
    AnthropicStructured,
    /// One tool the model is forced to call (`tool_choice: tool`); older
    /// models. Newer ones answer this with 400.
    AnthropicForcedTool,
    /// The same tool without `tool_choice` (auto).
    AnthropicAutoTool,
    /// No tool, no format: JSON read from the text.
    AnthropicPrompt,
    /// `response_format: json_schema` (strict structured output).
    OpenAiSchema(TokenField),
    /// `response_format: json_object`.
    OpenAiObject(TokenField),
    /// No `response_format`.
    OpenAiPrompt(TokenField),
    /// `AI_FAKE_PROVIDER`: structured answers.
    FakeStructured,
    /// `AI_FAKE_PROVIDER`: the structured mode "was refused".
    FakePrompt,
}

/// Anthropic rungs, strongest first.
const ANTHROPIC_LADDER: [OutputMode; 4] = [
    OutputMode::AnthropicStructured,
    OutputMode::AnthropicForcedTool,
    OutputMode::AnthropicAutoTool,
    OutputMode::AnthropicPrompt,
];

/// OpenAI-compatible rungs, strongest first. Each format is tried with both
/// names of the token cap, because the error text that names the field is
/// not the same on every endpoint.
const OPENAI_LADDER: [OutputMode; 6] = [
    OutputMode::OpenAiSchema(TokenField::MaxTokens),
    OutputMode::OpenAiSchema(TokenField::MaxCompletionTokens),
    OutputMode::OpenAiObject(TokenField::MaxTokens),
    OutputMode::OpenAiObject(TokenField::MaxCompletionTokens),
    OutputMode::OpenAiPrompt(TokenField::MaxTokens),
    OutputMode::OpenAiPrompt(TokenField::MaxCompletionTokens),
];

const ALL_MODES: [OutputMode; 12] = [
    ANTHROPIC_LADDER[0],
    ANTHROPIC_LADDER[1],
    ANTHROPIC_LADDER[2],
    ANTHROPIC_LADDER[3],
    OPENAI_LADDER[0],
    OPENAI_LADDER[1],
    OPENAI_LADDER[2],
    OPENAI_LADDER[3],
    OPENAI_LADDER[4],
    OPENAI_LADDER[5],
    OutputMode::FakeStructured,
    OutputMode::FakePrompt,
];

impl OutputMode {
    pub const fn as_str(self) -> &'static str {
        use TokenField::{MaxCompletionTokens as Completion, MaxTokens as Max};
        match self {
            Self::AnthropicStructured => "anthropic.structured",
            Self::AnthropicForcedTool => "anthropic.forced_tool",
            Self::AnthropicAutoTool => "anthropic.auto_tool",
            Self::AnthropicPrompt => "anthropic.prompt",
            Self::OpenAiSchema(Max) => "openai.json_schema",
            Self::OpenAiSchema(Completion) => "openai.json_schema.max_completion_tokens",
            Self::OpenAiObject(Max) => "openai.json_object",
            Self::OpenAiObject(Completion) => "openai.json_object.max_completion_tokens",
            Self::OpenAiPrompt(Max) => "openai.prompt",
            Self::OpenAiPrompt(Completion) => "openai.prompt.max_completion_tokens",
            Self::FakeStructured => "fake.structured",
            Self::FakePrompt => "fake.prompt",
        }
    }

    /// `None` for a label this version does not know (written by another
    /// version): the adapter then starts at its strongest rung.
    pub fn parse(label: &str) -> Option<Self> {
        ALL_MODES.into_iter().find(|mode| mode.as_str() == label)
    }
}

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
    /// The shape that worked last time; `None` starts at the strongest.
    pub mode: Option<OutputMode>,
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
    /// The request shape that produced this answer.
    pub mode: OutputMode,
    /// The output cap actually sent. Lower than asked when the provider said
    /// the cap was over the model's limit (temuan 2026-12-09, D).
    pub max_tokens: u32,
}

/// Why a generate call produced no answer. Carries no provider text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenerateError {
    /// Worth another try (`docs/TRD.md` 6.14, Coba ulang).
    Transient { retry_after: Option<Duration> },
    /// The call ran out of its own time budget (`AI_TIMEOUT_SECONDS`).
    /// Retried like a transient failure; when every try timed out the
    /// request ends as `timeout`.
    TimedOut,
    /// Key, balance, model, or a model that refuses every request shape:
    /// the configuration needs the super admin.
    Permanent(ConnectionFailure),
    /// The provider refused this request for another reason (including a
    /// safety refusal of the model).
    Rejected,
}

/// Status, `Retry-After`, and size-limited body of one call.
type RawAnswer = (StatusCode, Option<Duration>, Vec<u8>);

/// Sends the request and reads the answer, leaving transport errors to the
/// caller (a generate call and a connection test map them differently).
async fn send_raw(request: RequestBuilder) -> Result<RawAnswer, reqwest::Error> {
    let response = request.send().await?;
    let status = response.status();
    let retry_after = response
        .headers()
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok())
        .map(Duration::from_secs);
    let body = read_limited(response).await?;
    Ok((status, retry_after, body))
}

/// A transport failure of a generate call (including its own timeout) is
/// transient.
fn transient(err: reqwest::Error) -> GenerateError {
    let timed_out = err.is_timeout();
    transport_failure(err);
    if timed_out {
        GenerateError::TimedOut
    } else {
        GenerateError::Transient { retry_after: None }
    }
}

/// `error.type` (or `code` / `status`) and `error.message` of a provider
/// error body, for the log only. The key and key-shaped words are masked
/// and the message is cut to [`MAX_LOGGED_MESSAGE`] characters.
fn provider_error_summary(body: &[u8], key: &str) -> (String, String) {
    let value: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    let error = value.get("error").unwrap_or(&value);
    let string = |field: &str| error.get(field).and_then(Value::as_str);
    let kind = ["type", "code", "status"]
        .iter()
        .find_map(|field| string(field))
        .unwrap_or("");
    let message = redact(string("message").unwrap_or(""), key);
    let message = if message.chars().count() > MAX_LOGGED_MESSAGE {
        let mut cut: String = message.chars().take(MAX_LOGGED_MESSAGE).collect();
        cut.push('…');
        cut
    } else {
        message
    };
    (redact(kind, key), message)
}

/// Masks the key itself and every word that looks like a credential.
fn redact(text: &str, key: &str) -> String {
    const MASK: &str = "[disembunyikan]";
    let text = if key.len() >= 8 {
        text.replace(key, MASK)
    } else {
        text.to_owned()
    };
    let is_word = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    let looks_like_secret = |word: &str| {
        let lower = word.to_ascii_lowercase();
        let prefixed = ["sk-", "sk_", "aiza", "key-", "xai-", "gsk_"]
            .iter()
            .any(|prefix| lower.starts_with(prefix));
        let long_mixed = word.len() >= 32
            && word.chars().any(|c| c.is_ascii_digit())
            && word.chars().any(|c| c.is_ascii_alphabetic());
        (prefixed && word.len() >= 8) || long_mixed
    };
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        if looks_like_secret(word) {
            out.push_str(MASK);
        } else {
            out.push_str(word);
        }
        word.clear();
    };
    for c in text.chars() {
        if is_word(c) {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// Class of a non-success generate answer, without logging it.
fn generate_class(
    status: StatusCode,
    retry_after: Option<Duration>,
    body: &[u8],
) -> (GenerateError, &'static str) {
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
    match classify_failure(status.as_u16(), billing, auth, model) {
        FailureClass::Transient => (GenerateError::Transient { retry_after }, "transient"),
        FailureClass::Permanent(failure) => (GenerateError::Permanent(failure), failure.as_str()),
        FailureClass::Rejected => (GenerateError::Rejected, "rejected"),
    }
}

/// Words of an error that is about the output token cap.
const TOKEN_CAP_FIELDS: [&str; 5] = [
    "max_tokens",
    "max_completion_tokens",
    "max_output_tokens",
    "maxoutputtokens",
    "output tokens",
];

/// Words saying a parameter is not understood at all, as opposed to a value
/// that is too large.
const UNSUPPORTED_PARAMETER: [&str; 5] = [
    "unsupported",
    "not supported",
    "unrecognized",
    "unknown parameter",
    "instead",
];

/// A refusal of the output cap as too large for the model: the cap to try
/// next on the same rung, or `None` when the refusal is about something
/// else. The limit named in the message is used when there is one below the
/// current cap; otherwise the cap is halved (temuan 2026-12-09, 3.1).
fn lowered_cap(answer: &RawAnswer, current: u32) -> Option<u32> {
    let (status, _, body) = answer;
    if !matches!(status.as_u16(), 400 | 422) {
        return None;
    }
    let text = error_text(body);
    let about_cap = TOKEN_CAP_FIELDS.iter().any(|field| text.contains(field));
    if !about_cap || UNSUPPORTED_PARAMETER.iter().any(|word| text.contains(word)) {
        return None;
    }
    let named = text
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|digits| digits.parse::<u32>().ok())
        .filter(|n| (MIN_TOKEN_CAP..current).contains(n))
        .max();
    let next = named.unwrap_or(current / 2);
    (next >= MIN_TOKEN_CAP && next < current).then_some(next)
}

/// A prompt over the model's context window: no other shape or cap helps.
fn prompt_too_long(answer: &RawAnswer) -> bool {
    let text = error_text(&answer.2);
    [
        "prompt is too long",
        "context length",
        "context window",
        "too many tokens",
    ]
    .iter()
    .any(|needle| text.contains(needle))
}

/// `true` for a `400` or `422` that names no known cause: the request shape
/// may be what the model refuses, so the ladder steps down. A cap that is
/// too large and a prompt that is too long are recognised first and never
/// step down (temuan 2026-12-09, D and E).
fn shape_refused(answer: &RawAnswer, max_tokens: u32) -> bool {
    let (status, retry_after, body) = answer;
    matches!(status.as_u16(), 400 | 422)
        && generate_class(*status, *retry_after, body).0 == GenerateError::Rejected
        && lowered_cap(answer, max_tokens).is_none()
        && !prompt_too_long(answer)
}

/// Maps a non-success answer of a generate call and logs the status, the
/// mode, the chosen class, and the masked `error.type` / `error.message`.
fn classify_generate(answer: &RawAnswer, mode: OutputMode, key: &str) -> GenerateError {
    let (status, retry_after, body) = answer;
    let (error, label) = generate_class(*status, *retry_after, body);
    let (error_type, error_message) = provider_error_summary(body, key);
    tracing::warn!(
        status = status.as_u16(),
        mode = mode.as_str(),
        class = label,
        error_type,
        error_message,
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

/// Maps a non-success provider response to the fixed reason catalogue and
/// logs the status, the reason, and the masked `error.type` / `error.message`.
fn classify(status: StatusCode, body: &[u8], probing: bool, key: &str) -> ConnectionFailure {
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
    let (error_type, error_message) = provider_error_summary(body, key);
    tracing::warn!(
        status = status.as_u16(),
        reason = failure.as_str(),
        error_type,
        error_message,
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

fn probe_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["ok"],
        "properties": { "ok": { "type": "boolean" } },
    })
}

/// The wire side of one HTTP adapter; the ladder itself is shared.
trait HttpAdapter: Sync {
    /// Rungs, strongest first.
    fn ladder(&self) -> &'static [OutputMode];
    fn key(&self) -> &str;
    /// The request for one rung, without its timeout.
    fn build(&self, request: &GenerateRequest<'_>, mode: OutputMode) -> RequestBuilder;
    /// Reads a 2xx answer. A safety refusal is [`GenerateError::Rejected`],
    /// never an empty success.
    fn output(&self, body: &[u8], mode: OutputMode) -> Result<GenerateOutput, GenerateError>;
    /// A 2xx probe answer is in this API's shape.
    fn accepts(&self, body: &[u8]) -> bool;
    /// Reason for a 2xx probe answer in another shape.
    fn foreign_shape(&self) -> ConnectionFailure;
    /// Reason for a probe that ended on a non-success answer.
    fn probe_failure(&self, status: StatusCode, body: &[u8]) -> ConnectionFailure {
        classify(status, body, true, self.key())
    }
    /// A rung the refusal itself points to, before the ladder order.
    fn hint(&self, _current: OutputMode, _body: &[u8]) -> Option<OutputMode> {
        None
    }
}

/// How the ladder ended.
struct LadderEnd {
    mode: OutputMode,
    answer: RawAnswer,
    /// Every rung was refused with an unexplained 400.
    exhausted: bool,
}

/// Runs the ladder from `request.mode` (or the strongest rung) until an
/// answer that is not an unexplained 400. Starting mid-ladder, a refusal goes
/// back to the rungs above too, so a model that changed behaviour is found
/// again.
async fn run_ladder<A: HttpAdapter>(
    adapter: &A,
    request: &GenerateRequest<'_>,
    timeout: Option<Duration>,
) -> Result<LadderEnd, reqwest::Error> {
    let ladder = adapter.ladder();
    let mut mode = request
        .mode
        .filter(|mode| ladder.contains(mode))
        .unwrap_or(ladder[0]);
    let mut tried: Vec<OutputMode> = Vec::with_capacity(ladder.len());
    loop {
        tried.push(mode);
        let builder = adapter.build(request, mode);
        let builder = match timeout {
            Some(timeout) => builder.timeout(timeout),
            None => builder,
        };
        let answer = send_raw(builder).await?;
        if !shape_refused(&answer, request.max_tokens) {
            return Ok(LadderEnd {
                mode,
                answer,
                exhausted: false,
            });
        }
        let position = ladder.iter().position(|m| *m == mode).unwrap_or(0);
        let next = adapter
            .hint(mode, &answer.2)
            .into_iter()
            .chain(ladder[position + 1..].iter().copied())
            .chain(ladder[..position].iter().copied())
            .find(|candidate| !tried.contains(candidate));
        let (error_type, error_message) = provider_error_summary(&answer.2, adapter.key());
        tracing::warn!(
            status = answer.0.as_u16(),
            mode = mode.as_str(),
            next_mode = next.map(OutputMode::as_str),
            error_type,
            error_message,
            "provider AI menolak bentuk permintaan"
        );
        match next {
            Some(next) => mode = next,
            None => {
                return Ok(LadderEnd {
                    mode,
                    answer,
                    exhausted: true,
                });
            }
        }
    }
}

/// [`AiProvider::generate`] for an HTTP adapter.
///
/// A ladder that runs out is a configuration problem only while no shape is
/// known for this configuration. When a known shape stops working for one
/// request (a request too large for the model, say), the request fails
/// without switching the feature off for the whole school.
async fn http_generate<A: HttpAdapter>(
    adapter: &A,
    request: &GenerateRequest<'_>,
) -> Result<GenerateOutput, GenerateError> {
    let mut attempt = *request;
    let end = loop {
        let end = run_ladder(adapter, &attempt, Some(attempt.timeout))
            .await
            .map_err(transient)?;
        // A cap over the model's limit is not a refused shape: the same rung
        // is asked again with a smaller cap.
        let lower = (!end.answer.0.is_success())
            .then(|| lowered_cap(&end.answer, attempt.max_tokens))
            .flatten();
        let Some(lower) = lower else {
            break end;
        };
        let (error_type, error_message) = provider_error_summary(&end.answer.2, adapter.key());
        tracing::warn!(
            status = end.answer.0.as_u16(),
            mode = end.mode.as_str(),
            max_tokens = attempt.max_tokens,
            next_max_tokens = lower,
            error_type,
            error_message,
            "provider AI menolak plafon token; plafon diturunkan"
        );
        attempt = GenerateRequest {
            max_tokens: lower,
            mode: Some(end.mode),
            ..attempt
        };
    };
    if end.answer.0.is_success() {
        return adapter
            .output(&end.answer.2, end.mode)
            .map(|output| GenerateOutput {
                max_tokens: attempt.max_tokens,
                ..output
            });
    }
    if end.exhausted {
        tracing::warn!(
            model = request.model,
            known_mode = request.mode.map(OutputMode::as_str),
            "semua bentuk permintaan ditolak provider AI"
        );
        return Err(if request.mode.is_some() {
            GenerateError::Rejected
        } else {
            GenerateError::Permanent(ConnectionFailure::ModelUnsupported)
        });
    }
    Err(classify_generate(&end.answer, end.mode, adapter.key()))
}

/// [`AiProvider::probe`] for an HTTP adapter: a tiny generate call.
async fn http_probe<A: HttpAdapter>(adapter: &A, model: &str) -> ProviderResult<OutputMode> {
    let schema = probe_schema();
    let request = GenerateRequest {
        model,
        prompt: PROBE_PROMPT,
        schema_name: PROBE_SCHEMA_NAME,
        schema: &schema,
        max_tokens: PROBE_MAX_TOKENS,
        // Not used: the caller bounds the whole connection test.
        timeout: Duration::ZERO,
        mode: None,
    };
    let end = run_ladder(adapter, &request, None)
        .await
        .map_err(transport_failure)?;
    let (status, _, body) = &end.answer;
    if status.is_success() {
        return if adapter.accepts(body) {
            Ok(end.mode)
        } else {
            Err(adapter.foreign_shape())
        };
    }
    if end.exhausted {
        tracing::warn!(model, "model menolak semua bentuk permintaan generate");
        return Err(ConnectionFailure::ModelUnsupported);
    }
    Err(adapter.probe_failure(*status, body))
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

    /// The Messages body of one rung: `model`, `max_tokens`, one user
    /// message, and what the rung adds. Never `temperature` / `top_p` /
    /// `top_k`, `thinking`, `system`, or an assistant prefill: newer models
    /// (e.g. `claude-fable-5-2`) refuse them.
    fn messages_payload(request: &GenerateRequest<'_>, mode: OutputMode) -> Value {
        let mut payload = json!({
            "model": request.model,
            "max_tokens": request.max_tokens,
            "messages": [{ "role": "user", "content": request.prompt }],
        });
        let tool = || {
            json!([{
                "name": ANSWER_TOOL,
                "description": ANSWER_TOOL_DESCRIPTION,
                "input_schema": provider_schema(request.schema, SchemaDialect::Full),
            }])
        };
        match mode {
            OutputMode::AnthropicStructured => {
                // Structured output takes only structural keywords; limits
                // are enforced by the server's own validation.
                payload["output_config"] = json!({
                    "format": {
                        "type": "json_schema",
                        "schema": provider_schema(request.schema, SchemaDialect::Structural),
                    },
                });
            }
            OutputMode::AnthropicForcedTool => {
                payload["tools"] = tool();
                payload["tool_choice"] = json!({ "type": "tool", "name": ANSWER_TOOL });
            }
            OutputMode::AnthropicAutoTool => payload["tools"] = tool(),
            _ => {}
        }
        payload
    }
}

/// A 2xx body that carries an `error` object and no answer: a provider
/// failure, not an empty answer (temuan 2026-12-09, I). Overload and rate
/// words make it transient; anything else rejects this one request.
fn error_in_success(value: &Value, answer_field: &str, mode: OutputMode) -> Option<GenerateError> {
    if value.get(answer_field).is_some() {
        return None;
    }
    let error = value.get("error")?;
    let text = error_text(error.to_string().as_bytes());
    let transient = [
        "overloaded",
        "rate",
        "timeout",
        "unavailable",
        "internal",
        "server",
        "capacity",
    ]
    .iter()
    .any(|word| text.contains(word));
    tracing::warn!(
        mode = mode.as_str(),
        transient,
        "provider AI membalas 2xx berisi error"
    );
    Some(if transient {
        GenerateError::Transient { retry_after: None }
    } else {
        GenerateError::Rejected
    })
}

/// Reads the tool call or else the `text` blocks (skipping `thinking`) and
/// the usage of an Anthropic Messages answer. A body in another shape yields
/// empty text, which then fails schema validation like any other malformed
/// answer. `stop_reason: refusal` is a refusal, not an empty success.
fn anthropic_output(body: &[u8], mode: OutputMode) -> Result<GenerateOutput, GenerateError> {
    let value: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    if let Some(error) = error_in_success(&value, "content", mode) {
        return Err(error);
    }
    let stop_reason = value.get("stop_reason").and_then(Value::as_str);
    if stop_reason == Some("refusal") {
        let category = value
            .pointer("/stop_details/category")
            .and_then(Value::as_str);
        tracing::warn!(
            mode = mode.as_str(),
            category,
            "model AI menolak menjawab (refusal)"
        );
        return Err(GenerateError::Rejected);
    }
    let blocks: &[Value] = value
        .get("content")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice);
    let is = |block: &Value, kind: &str| block.get("type").and_then(Value::as_str) == Some(kind);
    let tool_input = blocks
        .iter()
        .find(|block| is(block, "tool_use"))
        .and_then(|block| block.get("input"));
    let text = match tool_input {
        Some(input) => input.to_string(),
        None => blocks
            .iter()
            .filter(|block| is(block, "text"))
            .filter_map(|block| block.get("text").and_then(Value::as_str))
            .collect::<String>(),
    };
    let usage = value.get("usage").unwrap_or(&Value::Null);
    Ok(GenerateOutput {
        text,
        usage: Usage {
            input_tokens: token_count(usage, "input_tokens"),
            output_tokens: token_count(usage, "output_tokens"),
        },
        truncated: stop_reason == Some("max_tokens"),
        mode,
        max_tokens: 0,
    })
}

impl HttpAdapter for AnthropicProvider {
    fn ladder(&self) -> &'static [OutputMode] {
        &ANTHROPIC_LADDER
    }

    fn key(&self) -> &str {
        self.key.expose()
    }

    fn build(&self, request: &GenerateRequest<'_>, mode: OutputMode) -> RequestBuilder {
        self.request(self.client.post(format!("{}/v1/messages", self.base_url)))
            .header("content-type", "application/json")
            .body(Self::messages_payload(request, mode).to_string())
    }

    fn output(&self, body: &[u8], mode: OutputMode) -> Result<GenerateOutput, GenerateError> {
        anthropic_output(body, mode)
    }

    fn accepts(&self, body: &[u8]) -> bool {
        serde_json::from_slice::<Value>(body)
            .ok()
            .is_some_and(|v| v.get("content").is_some_and(Value::is_array))
    }

    fn foreign_shape(&self) -> ConnectionFailure {
        ConnectionFailure::Unreachable
    }
}

impl AiProvider for AnthropicProvider {
    async fn list_models(&self) -> ProviderResult<Option<Vec<String>>> {
        let url = format!("{}/v1/models?limit=1000", self.base_url);
        let (status, body) = send(self.request(self.client.get(url))).await?;
        if !status.is_success() {
            return Err(classify(status, &body, false, self.key.expose()));
        }
        model_ids(&body)
            .map(Some)
            .ok_or(ConnectionFailure::Unreachable)
    }

    async fn probe(&self, model: &str) -> ProviderResult<OutputMode> {
        http_probe(self, model).await
    }

    async fn generate(
        &self,
        request: &GenerateRequest<'_>,
    ) -> Result<GenerateOutput, GenerateError> {
        http_generate(self, request).await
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
    /// The chat completion body of one rung.
    fn chat_payload(request: &GenerateRequest<'_>, mode: OutputMode) -> Value {
        let mut payload = json!({
            "model": request.model,
            "messages": [{ "role": "user", "content": request.prompt }],
        });
        let field = match mode {
            OutputMode::OpenAiSchema(field) => {
                payload["response_format"] = json!({
                    "type": "json_schema",
                    "json_schema": {
                        "name": request.schema_name,
                        "strict": true,
                        "schema": provider_schema(request.schema, SchemaDialect::Structural),
                    },
                });
                field
            }
            OutputMode::OpenAiObject(field) => {
                payload["response_format"] = json!({ "type": "json_object" });
                field
            }
            OutputMode::OpenAiPrompt(field) => field,
            _ => TokenField::MaxTokens,
        };
        payload[field.name()] = json!(request.max_tokens);
        payload
    }
}

/// Reads `choices[0].message.content` and the usage of a chat completion. A
/// `refusal` or a `content_filter` stop is a refusal, not an empty success.
fn openai_output(body: &[u8], mode: OutputMode) -> Result<GenerateOutput, GenerateError> {
    let value: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    if let Some(error) = error_in_success(&value, "choices", mode) {
        return Err(error);
    }
    let finish = value
        .pointer("/choices/0/finish_reason")
        .and_then(Value::as_str);
    let refused = value
        .pointer("/choices/0/message/refusal")
        .and_then(Value::as_str)
        .is_some_and(|text| !text.is_empty());
    if refused || finish == Some("content_filter") {
        tracing::warn!(
            mode = mode.as_str(),
            finish_reason = finish,
            "model AI menolak menjawab (refusal)"
        );
        return Err(GenerateError::Rejected);
    }
    // A string, or (some endpoints) an array of parts of which the text
    // parts count (temuan 2026-12-09, H).
    let text = match value.pointer("/choices/0/message/content") {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter(|part| {
                part.get("type")
                    .and_then(Value::as_str)
                    .is_none_or(|kind| kind == "text" || kind == "output_text")
            })
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .collect(),
        _ => String::new(),
    };
    let usage = value.get("usage").unwrap_or(&Value::Null);
    Ok(GenerateOutput {
        text,
        usage: Usage {
            input_tokens: token_count(usage, "prompt_tokens"),
            output_tokens: token_count(usage, "completion_tokens"),
        },
        truncated: finish == Some("length"),
        mode,
        max_tokens: 0,
    })
}

impl HttpAdapter for OpenAiCompatProvider {
    fn ladder(&self) -> &'static [OutputMode] {
        &OPENAI_LADDER
    }

    fn key(&self) -> &str {
        self.key.expose()
    }

    fn build(&self, request: &GenerateRequest<'_>, mode: OutputMode) -> RequestBuilder {
        self.client
            .post(format!("{}/chat/completions", self.base_url))
            .bearer_auth(self.key.expose())
            .header("content-type", "application/json")
            .body(Self::chat_payload(request, mode).to_string())
    }

    fn output(&self, body: &[u8], mode: OutputMode) -> Result<GenerateOutput, GenerateError> {
        openai_output(body, mode)
    }

    fn accepts(&self, body: &[u8]) -> bool {
        serde_json::from_slice::<Value>(body)
            .ok()
            .is_some_and(|v| v.get("choices").is_some_and(Value::is_array))
    }

    fn foreign_shape(&self) -> ConnectionFailure {
        ConnectionFailure::NotOpenaiCompatible
    }

    fn probe_failure(&self, status: StatusCode, body: &[u8]) -> ConnectionFailure {
        // A non-JSON 404 means the path itself does not exist.
        if status == StatusCode::NOT_FOUND && serde_json::from_slice::<Value>(body).is_err() {
            return ConnectionFailure::NotOpenaiCompatible;
        }
        classify(status, body, true, self.key.expose())
    }

    /// A refusal that names `max_tokens` asks for the other name of the cap
    /// with the same format, before any weaker format.
    fn hint(&self, current: OutputMode, body: &[u8]) -> Option<OutputMode> {
        let text = error_text(body);
        if !text.contains("max_tokens") || text.contains("max_completion_tokens") {
            return None;
        }
        match current {
            OutputMode::OpenAiSchema(TokenField::MaxTokens) => {
                Some(OutputMode::OpenAiSchema(TokenField::MaxCompletionTokens))
            }
            OutputMode::OpenAiObject(TokenField::MaxTokens) => {
                Some(OutputMode::OpenAiObject(TokenField::MaxCompletionTokens))
            }
            OutputMode::OpenAiPrompt(TokenField::MaxTokens) => {
                Some(OutputMode::OpenAiPrompt(TokenField::MaxCompletionTokens))
            }
            _ => None,
        }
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
        Err(classify(status, &body, false, self.key.expose()))
    }

    async fn probe(&self, model: &str) -> ProviderResult<OutputMode> {
        http_probe(self, model).await
    }

    async fn generate(
        &self,
        request: &GenerateRequest<'_>,
    ) -> Result<GenerateOutput, GenerateError> {
        http_generate(self, request).await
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

/// The diagram of fake question `number` (S20): a right triangle whose label
/// carries the number, so every picture is a different file. The marker
/// words give the two kinds of diagram the server must refuse.
fn fake_figure(topic: &str, number: usize) -> String {
    if topic.contains("diagram cacat") {
        return r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 300"><polygon points="60,240"#
            .to_owned();
    }
    let script = if topic.contains("diagram skrip") {
        "<script>alert(1)</script>"
    } else {
        ""
    };
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 300">{script}<g fill="none" stroke="#1f2937" stroke-width="3"><polygon points="60,240 340,240 60,60"/><rect x="60" y="220" width="20" height="20"/></g><text x="200" y="272" font-size="20" text-anchor="middle">{base} cm</text><text x="30" y="155" font-size="20" text-anchor="middle">4 cm</text><text x="215" y="135" font-size="20">Soal {number}</text></svg>"##,
        base = number + 3,
    )
}

impl FakeProvider {
    /// Mode markers in the model name: `tanpa-terstruktur` (structured output
    /// "refused", the ladder ends on the prompt rung) and `tidak-didukung`
    /// (every shape refused).
    fn mode_for(model: &str) -> Option<OutputMode> {
        if model.contains("tidak-didukung") {
            None
        } else if model.contains("tanpa-terstruktur") {
            Some(OutputMode::FakePrompt)
        } else {
            Some(OutputMode::FakeStructured)
        }
    }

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

    async fn probe(&self, model: &str) -> ProviderResult<OutputMode> {
        if let Some(failure) = self.key_failure() {
            return Err(failure);
        }
        if model.contains("tidak-ada") {
            return Err(ConnectionFailure::ModelNotFound);
        }
        Self::mode_for(model).ok_or(ConnectionFailure::ModelUnsupported)
    }

    /// Canned answers chosen by marker words in the topic, so a browser test
    /// reaches every screen: `tidak relevan`, `sebagian` (relevance verdict),
    /// `lambat` (slow), `gagal` (provider refuses), `rusak` (not JSON).
    /// When the schema asks for figures (S20) every odd-numbered question
    /// carries a diagram; `diagram cacat` makes those diagrams broken XML and
    /// `diagram skrip` puts a script in them.
    async fn generate(
        &self,
        request: &GenerateRequest<'_>,
    ) -> Result<GenerateOutput, GenerateError> {
        if let Some(failure) = self.key_failure() {
            return Err(GenerateError::Permanent(failure));
        }
        let Some(mode) = Self::mode_for(request.model) else {
            return Err(if request.mode.is_some() {
                GenerateError::Rejected
            } else {
                GenerateError::Permanent(ConnectionFailure::ModelUnsupported)
            });
        };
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
                mode,
                max_tokens: request.max_tokens,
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
                mode,
                max_tokens: request.max_tokens,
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
        // Numbers continue across calls, so the batches of one request never
        // repeat a question.
        let first = FAKE_QUESTION_NUMBER.fetch_add(question_count, Ordering::Relaxed);
        let with_figures = request
            .schema
            .pointer("/properties/questions/items/properties/figure_svg")
            .is_some();
        let mut figures = 0usize;
        let questions: Vec<Value> = (first..first + question_count)
            .map(|number| {
                let options: Vec<String> = (1..=option_count)
                    .map(|option| format!("Pilihan {option} untuk soal {number}"))
                    .collect();
                let mut question = json!({
                    "text": format!("Soal contoh nomor {number} (provider tiruan)."),
                    "options": options,
                    "answer_index": 0,
                });
                if with_figures {
                    let figure = (number % 2 == 1).then(|| fake_figure(&topic, number));
                    figures += usize::from(figure.is_some());
                    question["figure_svg"] = json!(figure);
                }
                question
            })
            .collect();
        Ok(GenerateOutput {
            text: json!({ "questions": questions }).to_string(),
            usage: Usage {
                output_tokens: i64::try_from(question_count * 60 + figures * 400).unwrap_or(0),
                ..usage
            },
            truncated: false,
            mode,
            max_tokens: request.max_tokens,
        })
    }
}

/// Next question number of the fake provider.
static FAKE_QUESTION_NUMBER: AtomicUsize = AtomicUsize::new(1);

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

    async fn probe(&self, model: &str) -> ProviderResult<OutputMode> {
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
                classify(status(code), body.as_bytes(), probing, "sk-uji"),
                expected,
                "{code} {body}"
            );
        }
    }

    fn request<'a>(schema: &'a Value, mode: Option<OutputMode>) -> GenerateRequest<'a> {
        GenerateRequest {
            model: "claude-fable-5-2",
            prompt: "halo",
            schema_name: "relevansi-v1",
            schema,
            max_tokens: 400,
            timeout: Duration::from_secs(5),
            mode,
        }
    }

    /// Parameters that newer models refuse are never sent, in any rung.
    const NEVER_SENT: [&str; 6] = [
        "temperature",
        "top_p",
        "top_k",
        "thinking",
        "system",
        "stop",
    ];

    #[test]
    fn anthropic_rungs_send_only_what_each_needs() {
        let schema = crate::ai::prompt::relevance_schema();
        let req = request(&schema, None);
        for mode in ANTHROPIC_LADDER {
            let payload = AnthropicProvider::messages_payload(&req, mode);
            for rejected in NEVER_SENT {
                assert!(payload.get(rejected).is_none(), "{mode:?}: {rejected}");
            }
            let messages = payload["messages"].as_array().unwrap();
            assert_eq!(messages.len(), 1, "{mode:?}: no prefill");
            assert_eq!(messages[0]["role"], "user");
            assert_eq!(messages[0]["content"], "halo", "{mode:?}: same prompt");
        }
        let structured = AnthropicProvider::messages_payload(&req, OutputMode::AnthropicStructured);
        let format = &structured["output_config"]["format"];
        assert_eq!(format["type"], "json_schema");
        assert_eq!(format["schema"]["additionalProperties"], false);
        assert!(!format.to_string().contains("maxLength"));
        assert!(!format.to_string().contains("$schema"));
        assert!(structured.get("tools").is_none());
        assert!(structured.get("tool_choice").is_none());

        let forced = AnthropicProvider::messages_payload(&req, OutputMode::AnthropicForcedTool);
        assert_eq!(forced["tool_choice"]["type"], "tool");
        assert_eq!(forced["tools"][0]["name"], ANSWER_TOOL);
        assert!(forced.get("output_config").is_none());

        let auto = AnthropicProvider::messages_payload(&req, OutputMode::AnthropicAutoTool);
        assert!(auto.get("tool_choice").is_none());
        assert!(auto["tools"][0]["input_schema"]["properties"].is_object());

        let plain = AnthropicProvider::messages_payload(&req, OutputMode::AnthropicPrompt);
        for absent in ["output_config", "tools", "tool_choice"] {
            assert!(plain.get(absent).is_none(), "{absent}");
        }
    }

    #[test]
    fn openai_rungs_name_the_token_cap_and_format() {
        let schema = crate::ai::prompt::relevance_schema();
        let req = request(&schema, None);
        for mode in OPENAI_LADDER {
            let payload = OpenAiCompatProvider::chat_payload(&req, mode);
            for rejected in NEVER_SENT {
                assert!(payload.get(rejected).is_none(), "{mode:?}: {rejected}");
            }
            let (format, field) = match mode {
                OutputMode::OpenAiSchema(f) => (Some("json_schema"), f),
                OutputMode::OpenAiObject(f) => (Some("json_object"), f),
                OutputMode::OpenAiPrompt(f) => (None, f),
                _ => unreachable!(),
            };
            assert_eq!(payload[field.name()], 400, "{mode:?}");
            let other = match field {
                TokenField::MaxTokens => "max_completion_tokens",
                TokenField::MaxCompletionTokens => "max_tokens",
            };
            assert!(payload.get(other).is_none(), "{mode:?}");
            assert_eq!(
                payload
                    .pointer("/response_format/type")
                    .and_then(Value::as_str),
                format,
                "{mode:?}"
            );
        }
    }

    #[test]
    fn mode_labels_round_trip_and_unknown_labels_start_at_the_top() {
        for mode in ALL_MODES {
            assert_eq!(OutputMode::parse(mode.as_str()), Some(mode));
        }
        assert_eq!(OutputMode::parse("anthropic.versi-lain"), None);
    }

    #[test]
    fn anthropic_output_reads_tool_or_text_and_skips_thinking() {
        let body = br#"{"content":[
            {"type":"thinking","thinking":"","signature":"x"},
            {"type":"text","text":"{\"verdict\":"},
            {"type":"text","text":"\"relevant\"}"}
        ],"stop_reason":"end_turn","usage":{"input_tokens":7,"output_tokens":3}}"#;
        let output = anthropic_output(body, OutputMode::AnthropicStructured).unwrap();
        assert_eq!(output.text, r#"{"verdict":"relevant"}"#);
        assert_eq!(
            output.usage,
            Usage {
                input_tokens: 7,
                output_tokens: 3
            }
        );
        assert_eq!(output.mode, OutputMode::AnthropicStructured);
        assert!(!output.truncated);

        let tool = br#"{"content":[
            {"type":"text","text":"Baik."},
            {"type":"tool_use","name":"kirim_jawaban","input":{"ok":true}}
        ],"stop_reason":"tool_use","usage":{"input_tokens":1,"output_tokens":1}}"#;
        let output = anthropic_output(tool, OutputMode::AnthropicAutoTool).unwrap();
        assert_eq!(output.text, r#"{"ok":true}"#);

        let cut = br#"{"content":[{"type":"text","text":"{\"ok\""}],"stop_reason":"max_tokens","usage":{}}"#;
        assert!(
            anthropic_output(cut, OutputMode::AnthropicPrompt)
                .unwrap()
                .truncated
        );
    }

    #[test]
    fn refusals_are_rejections_not_empty_answers() {
        let refusal = br#"{"content":[],"stop_reason":"refusal","stop_details":{"type":"refusal","category":"cyber"},"usage":{"input_tokens":5,"output_tokens":0}}"#;
        assert_eq!(
            anthropic_output(refusal, OutputMode::AnthropicStructured),
            Err(GenerateError::Rejected)
        );
        let openai = br#"{"choices":[{"message":{"content":null,"refusal":"Maaf."},"finish_reason":"stop"}]}"#;
        assert_eq!(
            openai_output(openai, OutputMode::OpenAiSchema(TokenField::MaxTokens)),
            Err(GenerateError::Rejected)
        );
        let filtered =
            br#"{"choices":[{"message":{"content":""},"finish_reason":"content_filter"}]}"#;
        assert_eq!(
            openai_output(filtered, OutputMode::OpenAiPrompt(TokenField::MaxTokens)),
            Err(GenerateError::Rejected)
        );
    }

    #[test]
    fn error_summary_keeps_type_and_message_but_masks_keys() {
        let key = "sk-ant-api03-RAHASIA-0123456789";
        let body = format!(
            r#"{{"type":"error","error":{{"type":"invalid_request_error","message":"tool_choice: type \"tool\" and \"any\" are not supported for this model. key {key} / AIzaSyD-lainnya-123"}}}}"#
        );
        let (kind, message) = provider_error_summary(body.as_bytes(), key);
        assert_eq!(kind, "invalid_request_error");
        assert!(message.starts_with("tool_choice: type \"tool\" and \"any\" are not supported"));
        assert!(!message.contains(key));
        assert!(!message.contains("AIzaSyD"));
        assert!(message.contains("[disembunyikan]"));
        // Model names stay readable.
        let (_, model) = provider_error_summary(
            br#"{"error":{"type":"not_found_error","message":"model: claude-3-5-sonnet-20241022"}}"#,
            key,
        );
        assert_eq!(model, "model: claude-3-5-sonnet-20241022");
        // Gemini puts the kind under `status`; long messages are cut.
        let long = format!(
            r#"{{"error":{{"status":"INVALID_ARGUMENT","message":"{}"}}}}"#,
            "a ".repeat(400)
        );
        let (kind, message) = provider_error_summary(long.as_bytes(), key);
        assert_eq!(kind, "INVALID_ARGUMENT");
        assert_eq!(message.chars().count(), MAX_LOGGED_MESSAGE + 1);
        // Not JSON: nothing is logged from the body.
        assert_eq!(
            provider_error_summary(b"<html>sk-bocor-123456</html>", key),
            (String::new(), String::new())
        );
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
        assert_eq!(
            ok.probe("tiruan-cepat").await,
            Ok(OutputMode::FakeStructured)
        );
        assert_eq!(
            ok.probe("tiruan-tanpa-terstruktur").await,
            Ok(OutputMode::FakePrompt)
        );
        assert_eq!(
            ok.probe("tiruan-tidak-didukung").await,
            Err(ConnectionFailure::ModelUnsupported)
        );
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

    fn raw(code: u16, body: &str) -> RawAnswer {
        (status(code), None, body.as_bytes().to_vec())
    }

    /// Temuan 2026-12-09, D: a cap over the model's limit is retried on the
    /// same rung with the limit the provider names, or half the cap.
    #[test]
    fn a_cap_over_the_model_limit_is_lowered_not_a_shape_refusal() {
        let anthropic = raw(
            400,
            r#"{"type":"error","error":{"type":"invalid_request_error","message":"max_tokens: 64001 > 32000, which is the maximum allowed number of output tokens for claude-haiku-5-5"}}"#,
        );
        assert_eq!(lowered_cap(&anthropic, 64_001), Some(32_000));
        assert!(!shape_refused(&anthropic, 64_001));
        let openai = raw(
            400,
            r#"{"error":{"message":"max_tokens is too large: 20000. This model supports at most 16384 completion tokens, whereas you provided 20000.","type":"invalid_request_error","param":"max_tokens","code":"invalid_value"}}"#,
        );
        assert_eq!(lowered_cap(&openai, 20_000), Some(16_384));
        // 422 from an OpenAI-compatible server without a number: halved.
        let vllm = raw(
            422,
            r#"{"error":{"message":"max_completion_tokens exceeds the model limit"}}"#,
        );
        assert_eq!(lowered_cap(&vllm, 10_000), Some(5_000));
        // Never below the floor.
        assert_eq!(lowered_cap(&vllm, 1_500), None);
        // A field the model does not know is a shape matter, not a size.
        let unsupported = raw(
            400,
            r#"{"error":{"message":"Unsupported parameter: 'max_tokens' is not supported with this model. Use 'max_completion_tokens' instead."}}"#,
        );
        assert_eq!(lowered_cap(&unsupported, 10_000), None);
        assert!(shape_refused(&unsupported, 10_000));
        assert_eq!(lowered_cap(&raw(500, "{}"), 10_000), None);
    }

    /// Temuan 2026-12-09, E: 422 is a refused shape too, but a prompt over
    /// the context window is not.
    #[test]
    fn a_422_steps_down_the_ladder_but_a_long_prompt_does_not() {
        let refused = raw(422, r#"{"error":{"message":"response_format is invalid"}}"#);
        assert!(shape_refused(&refused, 8_000));
        let long = raw(
            400,
            r#"{"error":{"type":"invalid_request_error","message":"prompt is too long: 210000 tokens > 200000 maximum"}}"#,
        );
        assert!(!shape_refused(&long, 8_000));
        assert!(!shape_refused(
            &raw(429, r#"{"error":{"type":"rate_limit_error"}}"#),
            8_000
        ));
    }

    /// Temuan 2026-12-09, I: a 200 that carries an error is a failure.
    #[test]
    fn an_error_inside_a_success_body_is_not_an_empty_answer() {
        let overloaded = br#"{"error":{"type":"overloaded_error","message":"Overloaded"}}"#;
        assert_eq!(
            openai_output(overloaded, OutputMode::OpenAiPrompt(TokenField::MaxTokens)),
            Err(GenerateError::Transient { retry_after: None })
        );
        assert_eq!(
            anthropic_output(overloaded, OutputMode::AnthropicPrompt),
            Err(GenerateError::Transient { retry_after: None })
        );
        let refused = br#"{"error":{"message":"content policy"}}"#;
        assert_eq!(
            openai_output(refused, OutputMode::OpenAiPrompt(TokenField::MaxTokens)),
            Err(GenerateError::Rejected)
        );
        // An answer next to an `error: null` field is still an answer.
        let fine =
            br#"{"choices":[{"message":{"content":"ok"},"finish_reason":"stop"}],"error":null}"#;
        assert_eq!(
            openai_output(fine, OutputMode::OpenAiPrompt(TokenField::MaxTokens)).map(|o| o.text),
            Ok("ok".to_owned())
        );
    }

    /// Temuan 2026-12-09, H: `content` as an array of parts.
    #[test]
    fn openai_content_parts_are_joined() {
        let body = br#"{"choices":[{"message":{"content":[
            {"type":"reasoning","text":"pikir dulu"},
            {"type":"text","text":"{\"questions\":"},
            {"type":"output_text","text":"[]}"}
        ]},"finish_reason":"length"}]}"#;
        let output =
            openai_output(body, OutputMode::OpenAiPrompt(TokenField::MaxTokens)).expect("answer");
        assert_eq!(output.text, r#"{"questions":[]}"#);
        assert!(output.truncated);
    }
}
