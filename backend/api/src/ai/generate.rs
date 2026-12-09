//! The two provider calls of one generate request (`docs/TRD.md` 6.14):
//! relevance check and question generation, each with the retry rules of the
//! "Coba ulang" table and server-side validation of the answer.
//!
//! Nothing here touches the database or the room, so the manual quality
//! eval (`ai-eval`) runs exactly the code the application runs.

use std::{
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicI64, Ordering},
    },
    time::Duration,
};

use boemi_domain::ai::{
    ConnectionFailure,
    generation::{
        AiQuestionSet, GenerateParams, RELEVANCE_MAX_TOKENS, RelevanceOutput, SCHEMA_RETRIES,
        SchemaMismatch, TRANSIENT_RETRIES, generate_max_tokens, retry_delay,
    },
};
use serde_json::Value;

use super::{
    prompt::{
        GENERATE_SCHEMA_NAME, RELEVANCE_SCHEMA_NAME, generate_prompt, generate_schema,
        parse_questions, parse_relevance, relevance_prompt, relevance_schema,
    },
    provider::{AiProvider, GenerateError, GenerateRequest, OutputMode, Usage},
};

/// The request shape the model accepts, shared by both calls of one request:
/// seeded from `ai_config.verified_mode`, updated by every answer, so the
/// second call does not pay again for rungs the first one found refused.
#[derive(Debug, Default)]
pub struct ModeMemory(Mutex<Option<OutputMode>>);

impl ModeMemory {
    pub fn new(mode: Option<OutputMode>) -> Self {
        Self(Mutex::new(mode))
    }

    pub fn get(&self) -> Option<OutputMode> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, mode: OutputMode) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(mode);
    }
}

/// Tokens reported by the provider so far. Shared with the caller, so the
/// tokens of calls that already answered are still recorded when the request
/// is cancelled or runs out of time (FR-92).
#[derive(Debug, Default)]
pub struct UsageMeter {
    input: AtomicI64,
    output: AtomicI64,
}

impl UsageMeter {
    pub fn add(&self, usage: Usage) {
        self.input.fetch_add(usage.input_tokens, Ordering::Relaxed);
        self.output
            .fetch_add(usage.output_tokens, Ordering::Relaxed);
    }

    pub fn total(&self) -> Usage {
        Usage {
            input_tokens: self.input.load(Ordering::Relaxed),
            output_tokens: self.output.load(Ordering::Relaxed),
        }
    }

    /// Returns what was metered so far and starts again from zero, so tokens
    /// that were just written to the database are never written twice.
    pub fn take(&self) -> Usage {
        Usage {
            input_tokens: self.input.swap(0, Ordering::Relaxed),
            output_tokens: self.output.swap(0, Ordering::Relaxed),
        }
    }
}

/// How long to wait between retries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryPace {
    /// 1 s, then 3 s, honouring `Retry-After` (production).
    Standard,
    /// A few milliseconds: tests against the fake server.
    Fast,
}

impl RetryPace {
    fn delay(self, attempt: u32, retry_after: Option<Duration>) -> Duration {
        match self {
            Self::Standard => retry_delay(attempt, retry_after),
            Self::Fast => Duration::from_millis(10),
        }
    }
}

/// Why a call ended without a usable answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallFailure {
    /// The answer did not match the schema, also after one more try.
    InvalidOutput,
    /// The provider refused or stayed unreachable. `Some` names a
    /// configuration problem the super admin has to fix.
    Provider(Option<ConnectionFailure>),
}

/// Settings shared by both calls of one request.
#[derive(Debug, Clone, Copy)]
pub struct CallSettings<'a> {
    pub model: &'a str,
    /// Budget of one HTTP call; the whole request has its own deadline.
    pub call_timeout: Duration,
    pub pace: RetryPace,
    pub mode: &'a ModeMemory,
}

/// Names how an answer missed the schema, for the log: a fixed label derived
/// from our own schema, so no provider text can end up in it.
fn mismatch_shape(text: &str, schema: &Value) -> &'static str {
    let text = text.trim();
    if text.is_empty() {
        return "empty";
    }
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return "not_json";
    };
    let Some(object) = value.as_object() else {
        return "not_object";
    };
    let required = schema.get("required").and_then(Value::as_array);
    let missing = required.is_some_and(|fields| {
        fields
            .iter()
            .filter_map(Value::as_str)
            .any(|field| !object.contains_key(field))
    });
    if missing {
        return "missing_field";
    }
    let known = schema.get("properties").and_then(Value::as_object);
    if known.is_some_and(|known| object.keys().any(|key| !known.contains_key(key))) {
        return "unknown_field";
    }
    "value"
}

/// Calls the provider until the answer parses, within the retry limits:
/// transient failures up to [`TRANSIENT_RETRIES`] more times, a schema
/// mismatch [`SCHEMA_RETRIES`] more time, anything else not at all.
async fn call_structured<P, T>(
    provider: &P,
    request: &GenerateRequest<'_>,
    parse: impl Fn(&str) -> Result<T, SchemaMismatch>,
    meter: &UsageMeter,
    pace: RetryPace,
    memory: &ModeMemory,
) -> Result<T, CallFailure>
where
    P: AiProvider + Sync,
{
    let mut transient_retries = 0;
    let mut schema_retries = 0;
    loop {
        let attempt = GenerateRequest {
            mode: memory.get(),
            ..*request
        };
        match provider.generate(&attempt).await {
            Ok(output) => {
                meter.add(output.usage);
                memory.set(output.mode);
                match parse(&output.text) {
                    Ok(value) => return Ok(value),
                    Err(SchemaMismatch) => {
                        let retry = schema_retries < SCHEMA_RETRIES;
                        // Fixed labels and counts only, never the answer itself.
                        tracing::warn!(
                            schema = request.schema_name,
                            shape = mismatch_shape(&output.text, request.schema),
                            truncated = output.truncated,
                            output_tokens = output.usage.output_tokens,
                            max_tokens = request.max_tokens,
                            mode = output.mode.as_str(),
                            retry,
                            "jawaban provider AI tidak cocok skema"
                        );
                        if !retry {
                            return Err(CallFailure::InvalidOutput);
                        }
                        schema_retries += 1;
                    }
                }
            }
            Err(GenerateError::Transient { retry_after })
                if transient_retries < TRANSIENT_RETRIES =>
            {
                transient_retries += 1;
                tokio::time::sleep(pace.delay(transient_retries, retry_after)).await;
            }
            Err(GenerateError::Transient { .. } | GenerateError::Rejected) => {
                return Err(CallFailure::Provider(None));
            }
            Err(GenerateError::Permanent(failure)) => {
                return Err(CallFailure::Provider(Some(failure)));
            }
        }
    }
}

/// Call 1: is the topic material of this grade and subject (FR-91)?
pub async fn check_relevance<P: AiProvider + Sync>(
    provider: &P,
    params: &GenerateParams,
    settings: CallSettings<'_>,
    meter: &UsageMeter,
) -> Result<RelevanceOutput, CallFailure> {
    let prompt = relevance_prompt(params);
    let schema = relevance_schema();
    let request = GenerateRequest {
        model: settings.model,
        prompt: &prompt,
        schema_name: RELEVANCE_SCHEMA_NAME,
        schema: &schema,
        max_tokens: RELEVANCE_MAX_TOKENS,
        timeout: settings.call_timeout,
        mode: None,
    };
    call_structured(
        provider,
        &request,
        parse_relevance,
        meter,
        settings.pace,
        settings.mode,
    )
    .await
}

/// Call 2: the questions, as `soal-pg-v2`. The caller still runs
/// `check_drafts` on the result.
pub async fn generate_questions<P: AiProvider + Sync>(
    provider: &P,
    params: &GenerateParams,
    settings: CallSettings<'_>,
    meter: &UsageMeter,
) -> Result<AiQuestionSet, CallFailure> {
    let prompt = generate_prompt(params);
    let schema = generate_schema(params.option_count);
    let request = GenerateRequest {
        model: settings.model,
        prompt: &prompt,
        schema_name: GENERATE_SCHEMA_NAME,
        schema: &schema,
        max_tokens: generate_max_tokens(
            u32::try_from(params.question_count).unwrap_or(0),
            u32::try_from(params.option_count).unwrap_or(0),
        ),
        timeout: settings.call_timeout,
        mode: None,
    };
    call_structured(
        provider,
        &request,
        parse_questions,
        meter,
        settings.pace,
        settings.mode,
    )
    .await
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use boemi_domain::ai::generation::{Difficulty, Level, Verdict};

    use super::*;
    use crate::ai::provider::{GenerateOutput, ProviderResult};

    /// Answers from a script and records what it was asked.
    struct Scripted {
        replies: Mutex<Vec<Result<GenerateOutput, GenerateError>>>,
        seen: Mutex<Vec<(String, String, u32)>>,
        modes: Mutex<Vec<Option<OutputMode>>>,
    }

    impl Scripted {
        fn new(mut replies: Vec<Result<GenerateOutput, GenerateError>>) -> Self {
            replies.reverse();
            Self {
                replies: Mutex::new(replies),
                seen: Mutex::new(Vec::new()),
                modes: Mutex::new(Vec::new()),
            }
        }

        fn calls(&self) -> usize {
            self.seen.lock().expect("lock").len()
        }
    }

    impl AiProvider for Scripted {
        async fn list_models(&self) -> ProviderResult<Option<Vec<String>>> {
            Ok(None)
        }

        async fn probe(&self, _model: &str) -> ProviderResult<OutputMode> {
            Ok(OutputMode::FakeStructured)
        }

        async fn generate(
            &self,
            request: &GenerateRequest<'_>,
        ) -> Result<GenerateOutput, GenerateError> {
            self.modes.lock().expect("lock").push(request.mode);
            self.seen.lock().expect("lock").push((
                request.schema_name.to_owned(),
                request.prompt.to_owned(),
                request.max_tokens,
            ));
            self.replies
                .lock()
                .expect("lock")
                .pop()
                .unwrap_or(Err(GenerateError::Rejected))
        }
    }

    fn params() -> GenerateParams {
        GenerateParams {
            level: Level::Smp,
            grade: 7,
            subject: "Bahasa Indonesia".to_owned(),
            topic: "Teks prosedur".to_owned(),
            difficulty: Difficulty::Easy,
            option_count: 3,
            question_count: 2,
        }
    }

    fn settings() -> CallSettings<'static> {
        CallSettings {
            model: "model-uji",
            call_timeout: Duration::from_secs(5),
            pace: RetryPace::Fast,
            // A fresh memory per test; leaked so the settings stay `'static`.
            mode: Box::leak(Box::new(ModeMemory::default())),
        }
    }

    fn answer(text: &str, input: i64, output: i64) -> Result<GenerateOutput, GenerateError> {
        Ok(GenerateOutput {
            text: text.to_owned(),
            usage: Usage {
                input_tokens: input,
                output_tokens: output,
            },
            truncated: false,
            mode: OutputMode::FakeStructured,
        })
    }

    #[test]
    fn mismatch_shape_names_the_cause_without_quoting_the_answer() {
        let schema = relevance_schema();
        for (text, shape) in [
            ("  ", "empty"),
            ("Maaf, tidak bisa.", "not_json"),
            (r#"{"verdict":"relevant","reason":"terpoto"#, "not_json"),
            ("[]", "not_object"),
            (r#"{"verdict":"relevant","reason":"ok"}"#, "missing_field"),
            (
                r#"{"verdict":"relevant","reason":"ok","suggestions":[],"note":"x"}"#,
                "unknown_field",
            ),
            (
                r#"{"verdict":"maybe","reason":"ok","suggestions":[]}"#,
                "value",
            ),
        ] {
            assert_eq!(mismatch_shape(text, &schema), shape, "{text}");
        }
    }

    const QUESTIONS: &str =
        r#"{"questions":[{"text":"Soal","options":["a","b","c"],"answer_index":1}]}"#;
    const RELEVANT: &str = r#"{"verdict":"relevant","reason":"Sesuai","suggestions":[]}"#;
    const TRANSIENT: Result<GenerateOutput, GenerateError> =
        Err(GenerateError::Transient { retry_after: None });

    #[tokio::test]
    async fn first_valid_answer_is_returned_and_metered() {
        let provider = Scripted::new(vec![answer(QUESTIONS, 100, 40)]);
        let meter = UsageMeter::default();
        let set = generate_questions(&provider, &params(), settings(), &meter)
            .await
            .expect("valid");
        assert_eq!(set.questions.len(), 1);
        assert_eq!(provider.calls(), 1);
        assert_eq!(
            meter.total(),
            Usage {
                input_tokens: 100,
                output_tokens: 40
            }
        );
        let seen = provider.seen.lock().expect("lock");
        assert_eq!(seen[0].0, "soal-pg-v2");
        assert!(seen[0].1.contains("<<<Teks prosedur>>>"));
        assert_eq!(seen[0].2, generate_max_tokens(2, 3));
    }

    #[tokio::test]
    async fn transient_failures_are_retried_twice_then_give_up() {
        let provider = Scripted::new(vec![TRANSIENT, TRANSIENT, answer(QUESTIONS, 10, 5)]);
        let meter = UsageMeter::default();
        assert!(
            generate_questions(&provider, &params(), settings(), &meter)
                .await
                .is_ok()
        );
        assert_eq!(provider.calls(), 3);

        let provider = Scripted::new(vec![
            TRANSIENT,
            TRANSIENT,
            TRANSIENT,
            answer(QUESTIONS, 1, 1),
        ]);
        let result = generate_questions(&provider, &params(), settings(), &meter).await;
        assert_eq!(result, Err(CallFailure::Provider(None)));
        assert_eq!(provider.calls(), 3);
    }

    #[tokio::test]
    async fn schema_mismatch_is_retried_once_and_every_answer_is_metered() {
        let provider = Scripted::new(vec![
            answer("bukan json", 50, 20),
            answer(QUESTIONS, 50, 30),
        ]);
        let meter = UsageMeter::default();
        assert!(
            generate_questions(&provider, &params(), settings(), &meter)
                .await
                .is_ok()
        );
        assert_eq!(provider.calls(), 2);
        assert_eq!(
            meter.total(),
            Usage {
                input_tokens: 100,
                output_tokens: 50
            }
        );

        let provider = Scripted::new(vec![
            answer("bukan json", 1, 1),
            answer(r#"{"questions":[]}"#, 1, 1),
            answer(QUESTIONS, 1, 1),
        ]);
        let result = generate_questions(&provider, &params(), settings(), &meter).await;
        assert_eq!(result, Err(CallFailure::InvalidOutput));
        assert_eq!(provider.calls(), 2);
    }

    #[tokio::test]
    async fn permanent_and_rejected_failures_are_never_retried() {
        let meter = UsageMeter::default();
        let provider = Scripted::new(vec![
            Err(GenerateError::Permanent(ConnectionFailure::InvalidKey)),
            answer(QUESTIONS, 1, 1),
        ]);
        let result = generate_questions(&provider, &params(), settings(), &meter).await;
        assert_eq!(
            result,
            Err(CallFailure::Provider(Some(ConnectionFailure::InvalidKey)))
        );
        assert_eq!(provider.calls(), 1);

        let provider = Scripted::new(vec![Err(GenerateError::Rejected), answer(QUESTIONS, 1, 1)]);
        let result = generate_questions(&provider, &params(), settings(), &meter).await;
        assert_eq!(result, Err(CallFailure::Provider(None)));
        assert_eq!(provider.calls(), 1);
    }

    #[tokio::test]
    async fn relevance_uses_its_own_schema_and_small_token_cap() {
        let provider = Scripted::new(vec![answer(RELEVANT, 80, 15)]);
        let meter = UsageMeter::default();
        let output = check_relevance(&provider, &params(), settings(), &meter)
            .await
            .expect("valid");
        assert_eq!(output.verdict, Verdict::Relevant);
        let seen = provider.seen.lock().expect("lock");
        assert_eq!(seen[0].0, "relevansi-v1");
        assert_eq!(seen[0].2, RELEVANCE_MAX_TOKENS);
    }

    #[tokio::test]
    async fn the_mode_that_answered_carries_over_to_the_next_call() {
        let prompt_mode = Ok(GenerateOutput {
            mode: OutputMode::FakePrompt,
            ..answer(RELEVANT, 1, 1).expect("ok")
        });
        let provider = Scripted::new(vec![prompt_mode, answer(QUESTIONS, 1, 1)]);
        let meter = UsageMeter::default();
        let settings = settings();
        check_relevance(&provider, &params(), settings, &meter)
            .await
            .expect("valid");
        assert_eq!(settings.mode.get(), Some(OutputMode::FakePrompt));
        generate_questions(&provider, &params(), settings, &meter)
            .await
            .expect("valid");
        let modes = provider.modes.lock().expect("lock").clone();
        assert_eq!(modes, vec![None, Some(OutputMode::FakePrompt)]);
        // The second answer came back in the structured mode: remembered too.
        assert_eq!(settings.mode.get(), Some(OutputMode::FakeStructured));
    }

    #[test]
    fn standard_pace_follows_the_domain_rule() {
        assert_eq!(RetryPace::Standard.delay(1, None), Duration::from_secs(1));
        assert_eq!(RetryPace::Standard.delay(2, None), Duration::from_secs(3));
        assert_eq!(
            RetryPace::Fast.delay(2, Some(Duration::from_secs(20))),
            Duration::from_millis(10)
        );
    }
}
