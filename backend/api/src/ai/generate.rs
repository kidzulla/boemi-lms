//! The provider calls of one generate request (`docs/TRD.md` 6.14):
//! relevance check and question generation, each with the retry rules of the
//! "Coba ulang" table and server-side validation of the answer.
//!
//! Questions are asked for in batches of [`BATCH_SIZE`] that run side by
//! side; each batch survives a cut-off answer (a larger cap, the complete
//! questions kept), and questions still missing get one top-up round. A
//! request succeeds with whatever passed the check, also when that is fewer
//! than asked (temuan 2026-12-09).
//!
//! Nothing here touches the database or the room, so the manual quality
//! eval (`ai-eval`) runs exactly the code the application runs.

use std::{
    future::Future,
    pin::Pin,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicI64, AtomicU32, Ordering},
    },
    time::Duration,
};

use boemi_domain::ai::{
    ConnectionFailure,
    generation::{
        AiQuestionSet, BATCH_CONCURRENCY, DiscardReason, DraftCheck, GENERATE_MAX_TOKENS_CAP,
        GenerateParams, RELEVANCE_MAX_TOKENS, RelevanceOutput, SCHEMA_RETRIES, TOP_UP_ROUNDS,
        TRANSIENT_RETRIES, batch_sizes, check_drafts, escalated_cap, generate_cap, retry_delay,
    },
};
use futures_util::{StreamExt, stream};
use serde_json::Value;

use super::{
    prompt::{
        GENERATE_SCHEMA_NAME, RELEVANCE_SCHEMA_NAME, generate_prompt, generate_schema,
        parse_questions, parse_relevance, relevance_prompt, relevance_schema,
    },
    provider::{AiProvider, GenerateError, GenerateOutput, GenerateRequest, OutputMode, Usage},
};

/// What one request has learned about the model, shared by all its calls:
/// the request shape it accepts (seeded from `ai_config.verified_mode`) and
/// the output cap that works, so later calls do not pay again for rungs or
/// caps an earlier call found refused.
#[derive(Debug, Default)]
pub struct ModeMemory {
    mode: Mutex<Option<OutputMode>>,
    /// Raised after a cut-off answer: later calls start at least this high.
    cap_floor: AtomicU32,
    /// The model's limit, learned from a refused cap; 0 = none known.
    cap_ceiling: AtomicU32,
}

impl ModeMemory {
    pub fn new(mode: Option<OutputMode>) -> Self {
        Self {
            mode: Mutex::new(mode),
            ..Self::default()
        }
    }

    pub fn get(&self) -> Option<OutputMode> {
        *self.mode.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, mode: OutputMode) {
        *self.mode.lock().unwrap_or_else(PoisonError::into_inner) = Some(mode);
    }

    fn ceiling(&self) -> u32 {
        match self.cap_ceiling.load(Ordering::Relaxed) {
            0 => GENERATE_MAX_TOKENS_CAP,
            limit => limit,
        }
    }

    /// The cap to send for a call that would like `wanted`.
    fn cap_for(&self, wanted: u32) -> u32 {
        wanted
            .max(self.cap_floor.load(Ordering::Relaxed))
            .min(self.ceiling())
    }

    fn raise_floor(&self, cap: u32) {
        self.cap_floor.fetch_max(cap, Ordering::Relaxed);
    }

    fn learn_ceiling(&self, limit: u32) {
        let current = self.cap_ceiling.load(Ordering::Relaxed);
        if current == 0 || limit < current {
            self.cap_ceiling.store(limit, Ordering::Relaxed);
        }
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
    /// The answer kept stopping at the output cap, also at the ceiling.
    Truncated,
    /// Every try of a call ran out of `AI_TIMEOUT_SECONDS`.
    Timeout,
    /// The provider refused or stayed unreachable. `Some` names a
    /// configuration problem the super admin has to fix.
    Provider(Option<ConnectionFailure>),
}

impl CallFailure {
    /// Which failure explains a request best when several batches failed:
    /// configuration first, then the provider, then cut-off answers.
    const fn weight(self) -> u8 {
        match self {
            Self::Provider(Some(_)) => 4,
            Self::Provider(None) => 3,
            Self::Timeout => 2,
            Self::Truncated => 1,
            Self::InvalidOutput => 0,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::InvalidOutput => "invalid_output",
            Self::Truncated => "truncated",
            Self::Timeout => "timeout",
            Self::Provider(Some(_)) => "config",
            Self::Provider(None) => "provider",
        }
    }
}

/// Turns a diagram that passed the allowlist into a picture (S20, ADR-26,
/// `docs/TRD.md` 6.16). The application rasterizes it and stores the WebP;
/// the eval only rasterizes. Kept behind a trait so this module stays free
/// of the database and the image store.
pub trait FigureRenderer: Send + Sync {
    /// The image key of the picture, or `None` when the diagram could not be
    /// rendered or stored: the question is then dropped, never shown without
    /// the figure it refers to (K12).
    fn render<'a>(
        &'a self,
        svg: &'a str,
    ) -> Pin<Box<dyn Future<Output = Option<String>> + Send + 'a>>;
}

/// For callers that never ask for figures: every diagram is refused.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoFigures;

impl FigureRenderer for NoFigures {
    fn render<'a>(
        &'a self,
        _svg: &'a str,
    ) -> Pin<Box<dyn Future<Output = Option<String>> + Send + 'a>> {
        Box::pin(async { None })
    }
}

/// Settings shared by both calls of one request.
#[derive(Clone, Copy)]
pub struct CallSettings<'a> {
    pub model: &'a str,
    /// Budget of one HTTP call; the whole request has its own deadline.
    pub call_timeout: Duration,
    pub pace: RetryPace,
    pub mode: &'a ModeMemory,
    /// Where the diagrams of this request become pictures (S20).
    pub figures: &'a dyn FigureRenderer,
}

impl std::fmt::Debug for CallSettings<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CallSettings")
            .field("model", &self.model)
            .field("call_timeout", &self.call_timeout)
            .field("pace", &self.pace)
            .finish_non_exhaustive()
    }
}

/// Stage 4 of 6.16 for one answer: every draft that carries a checked
/// diagram gets its picture, or is dropped with the reason counted. After
/// this no draft holds SVG any more.
async fn render_figures(check: &mut DraftCheck, renderer: &dyn FigureRenderer) {
    if check.drafts.iter().all(|draft| draft.figure_svg.is_none()) {
        return;
    }
    let mut kept = Vec::with_capacity(check.drafts.len());
    for mut draft in std::mem::take(&mut check.drafts) {
        let Some(svg) = draft.figure_svg.take() else {
            kept.push(draft);
            continue;
        };
        match renderer.render(&svg).await {
            Some(image_key) => {
                draft.image_key = Some(image_key);
                kept.push(draft);
            }
            None => {
                check.discarded += 1;
                check.reasons.push(DiscardReason::FigureRenderFailed);
            }
        }
    }
    check.drafts = kept;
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

/// One provider call with the transient retries of the "Coba ulang" table.
/// Remembers the shape and the cap the provider settled on.
async fn call_provider<P>(
    provider: &P,
    request: &GenerateRequest<'_>,
    meter: &UsageMeter,
    pace: RetryPace,
    memory: &ModeMemory,
) -> Result<GenerateOutput, CallFailure>
where
    P: AiProvider + Sync,
{
    let mut transient_retries = 0;
    loop {
        let attempt = GenerateRequest {
            mode: memory.get(),
            ..*request
        };
        match provider.generate(&attempt).await {
            Ok(output) => {
                meter.add(output.usage);
                memory.set(output.mode);
                if output.max_tokens > 0 && output.max_tokens < attempt.max_tokens {
                    memory.learn_ceiling(output.max_tokens);
                }
                return Ok(output);
            }
            Err(GenerateError::Transient { retry_after })
                if transient_retries < TRANSIENT_RETRIES =>
            {
                transient_retries += 1;
                tokio::time::sleep(pace.delay(transient_retries, retry_after)).await;
            }
            Err(GenerateError::TimedOut) if transient_retries < TRANSIENT_RETRIES => {
                transient_retries += 1;
                tokio::time::sleep(pace.delay(transient_retries, None)).await;
            }
            Err(GenerateError::TimedOut) => return Err(CallFailure::Timeout),
            Err(GenerateError::Transient { .. } | GenerateError::Rejected) => {
                return Err(CallFailure::Provider(None));
            }
            Err(GenerateError::Permanent(failure)) => {
                return Err(CallFailure::Provider(Some(failure)));
            }
        }
    }
}

/// Call 1: is the topic material of this grade and subject (FR-91)? A
/// cut-off answer is asked again with a doubled cap; an answer that does not
/// parse once more.
pub async fn check_relevance<P: AiProvider + Sync>(
    provider: &P,
    params: &GenerateParams,
    settings: CallSettings<'_>,
    meter: &UsageMeter,
) -> Result<RelevanceOutput, CallFailure> {
    let prompt = relevance_prompt(params);
    let schema = relevance_schema();
    let memory = settings.mode;
    let mut cap = RELEVANCE_MAX_TOKENS.min(memory.ceiling());
    let mut schema_retries = 0;
    loop {
        let request = GenerateRequest {
            model: settings.model,
            prompt: &prompt,
            schema_name: RELEVANCE_SCHEMA_NAME,
            schema: &schema,
            max_tokens: cap,
            timeout: settings.call_timeout,
            mode: None,
        };
        let output = call_provider(provider, &request, meter, settings.pace, memory).await?;
        cap = cap.min(memory.ceiling());
        if let Ok(relevance) = parse_relevance(&output.text) {
            return Ok(relevance);
        }
        let next_cap = escalated_cap(cap).min(memory.ceiling());
        let grow = output.truncated && next_cap > cap;
        let retry = grow || schema_retries < SCHEMA_RETRIES;
        tracing::warn!(
            schema = RELEVANCE_SCHEMA_NAME,
            shape = mismatch_shape(&output.text, &schema),
            truncated = output.truncated,
            output_tokens = output.usage.output_tokens,
            max_tokens = cap,
            next_max_tokens = grow.then_some(next_cap),
            mode = output.mode.as_str(),
            retry,
            "jawaban cek topik tidak cocok skema"
        );
        if grow {
            cap = next_cap;
        } else if retry {
            schema_retries += 1;
        } else if output.truncated {
            return Err(CallFailure::Truncated);
        } else {
            return Err(CallFailure::InvalidOutput);
        }
    }
}

/// What one batch call produced.
type BatchResult = Result<DraftCheck, CallFailure>;

/// One batch of `count` questions. Returns the checked drafts, possibly
/// fewer than asked or none (every question dropped: the reasons are in the
/// check); an error only when not a single question could be read.
async fn generate_batch<P: AiProvider + Sync>(
    provider: &P,
    params: &GenerateParams,
    count: u32,
    settings: CallSettings<'_>,
    meter: &UsageMeter,
) -> BatchResult {
    let batch = GenerateParams {
        question_count: i16::try_from(count).unwrap_or(i16::MAX),
        ..params.clone()
    };
    let option_count = usize::try_from(params.option_count).unwrap_or(0);
    let wanted = usize::try_from(count).unwrap_or(0);
    let prompt = generate_prompt(&batch);
    let schema = generate_schema(params.option_count, params.include_figures);
    let memory = settings.mode;
    let mut cap = memory.cap_for(generate_cap(
        count,
        u32::try_from(params.option_count).unwrap_or(0),
        params.include_figures,
    ));
    let mut schema_retries = 0;
    // Questions dropped by an earlier answer of this batch stay counted.
    let mut dropped = DraftCheck::default();
    loop {
        let request = GenerateRequest {
            model: settings.model,
            prompt: &prompt,
            schema_name: GENERATE_SCHEMA_NAME,
            schema: &schema,
            max_tokens: cap,
            timeout: settings.call_timeout,
            mode: None,
        };
        let output = call_provider(provider, &request, meter, settings.pace, memory).await?;
        cap = cap.min(memory.ceiling());
        let parsed = parse_questions(&output.text);
        let mut check = check_drafts(
            &AiQuestionSet {
                questions: parsed.questions,
            },
            option_count,
            wanted,
            params.include_figures,
        );
        render_figures(&mut check, settings.figures).await;
        check.discarded += parsed.malformed;
        check.reasons.extend(std::iter::repeat_n(
            DiscardReason::Malformed,
            parsed.malformed,
        ));
        let next_cap = escalated_cap(cap).min(memory.ceiling());
        if output.truncated {
            // Later calls of this request start higher.
            memory.raise_floor(next_cap);
        }
        let read_any = !check.drafts.is_empty() || check.discarded > 0;
        if read_any {
            if output.truncated || check.discarded > 0 || check.drafts.len() < wanted {
                tracing::info!(
                    schema = GENERATE_SCHEMA_NAME,
                    requested = count,
                    produced = check.drafts.len(),
                    discarded = check.discarded,
                    reasons = ?check.reason_counts(),
                    truncated = output.truncated,
                    salvaged = parsed.salvaged,
                    output_tokens = output.usage.output_tokens,
                    max_tokens = cap,
                    mode = output.mode.as_str(),
                    "batch soal AI tidak lengkap"
                );
            }
            dropped.merge(check, wanted);
            // Questions that were read but all dropped are asked once more.
            if dropped.drafts.is_empty() && schema_retries < SCHEMA_RETRIES {
                schema_retries += 1;
                continue;
            }
            return Ok(dropped);
        }
        let grow = output.truncated && next_cap > cap;
        let retry = grow || schema_retries < SCHEMA_RETRIES;
        // Fixed labels and counts only, never the answer itself.
        tracing::warn!(
            schema = GENERATE_SCHEMA_NAME,
            shape = mismatch_shape(&output.text, &schema),
            read_any,
            truncated = output.truncated,
            output_tokens = output.usage.output_tokens,
            max_tokens = cap,
            next_max_tokens = grow.then_some(next_cap),
            mode = output.mode.as_str(),
            retry,
            "jawaban provider AI tidak cocok skema"
        );
        if grow {
            cap = next_cap;
        } else if retry {
            schema_retries += 1;
        } else if dropped.discarded > 0 {
            // An earlier answer of this batch was read: its reasons count.
            return Ok(dropped);
        } else if output.truncated {
            return Err(CallFailure::Truncated);
        } else {
            return Err(CallFailure::InvalidOutput);
        }
    }
}

/// Call 2: the questions, as `soal-pg-v3`, already through `check_drafts`
/// and without twins. Succeeds with at least one draft; fails only when not
/// one question passed after every batch and the top-up round.
pub async fn generate_questions<P: AiProvider + Sync>(
    provider: &P,
    params: &GenerateParams,
    settings: CallSettings<'_>,
    meter: &UsageMeter,
) -> Result<DraftCheck, CallFailure> {
    let requested = u32::try_from(params.question_count).unwrap_or(0);
    let limit = usize::try_from(requested).unwrap_or(0);
    let mut check = DraftCheck::default();
    let mut failures: Vec<CallFailure> = Vec::new();
    let mut calls = 0usize;
    for round in 0..=TOP_UP_ROUNDS {
        let missing = requested.saturating_sub(u32::try_from(check.drafts.len()).unwrap_or(0));
        if missing == 0 {
            break;
        }
        // A provider that refused, stayed unreachable or slow, or needs its
        // configuration fixed is not asked again: only answers that were too
        // short, cut off, or did not parse get a top-up.
        if failures
            .iter()
            .any(|failure| matches!(failure, CallFailure::Provider(_) | CallFailure::Timeout))
        {
            break;
        }
        let sizes = batch_sizes(missing);
        calls += sizes.len();
        let results: Vec<BatchResult> = stream::iter(sizes)
            .map(|count| generate_batch(provider, params, count, settings, meter))
            .buffered(BATCH_CONCURRENCY)
            .collect()
            .await;
        for result in results {
            match result {
                Ok(batch) => check.merge(batch, limit),
                Err(failure) => failures.push(failure),
            }
        }
        if round > 0 || check.drafts.len() < limit {
            tracing::info!(
                round,
                requested,
                produced = check.drafts.len(),
                "putaran generate soal AI selesai"
            );
        }
    }
    let worst = failures.iter().copied().max_by_key(|f| f.weight());
    tracing::info!(
        requested,
        produced = check.drafts.len(),
        discarded = check.discarded,
        reasons = ?check.reason_counts(),
        calls,
        failed_calls = failures.len(),
        worst_failure = worst.map(CallFailure::label),
        "generate soal AI selesai"
    );
    if check.drafts.is_empty() {
        return Err(worst.unwrap_or(CallFailure::InvalidOutput));
    }
    Ok(check)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use boemi_domain::ai::generation::{Difficulty, Level, Verdict, generate_max_tokens};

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
            include_figures: false,
        }
    }

    fn settings() -> CallSettings<'static> {
        CallSettings {
            model: "model-uji",
            call_timeout: Duration::from_secs(5),
            pace: RetryPace::Fast,
            // A fresh memory per test; leaked so the settings stay `'static`.
            mode: Box::leak(Box::new(ModeMemory::default())),
            figures: &NoFigures,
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
            max_tokens: 0,
        })
    }

    fn cut_off(text: &str) -> Result<GenerateOutput, GenerateError> {
        Ok(GenerateOutput {
            truncated: true,
            ..answer(text, 10, 10).expect("ok")
        })
    }

    /// Answers every generate call with as many distinct questions as the
    /// prompt asks for, at most `per_answer`; numbers never repeat.
    struct Counting {
        next: AtomicU32,
        per_answer: usize,
        calls: Mutex<Vec<(usize, u32)>>,
    }

    impl Counting {
        fn new(per_answer: usize) -> Self {
            Self {
                next: AtomicU32::new(1),
                per_answer,
                calls: Mutex::new(Vec::new()),
            }
        }
    }

    impl AiProvider for Counting {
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
            let asked = request
                .prompt
                .split_whitespace()
                .find_map(|word| word.parse::<usize>().ok())
                .unwrap_or(1);
            self.calls
                .lock()
                .expect("lock")
                .push((asked, request.max_tokens));
            let n = asked.min(self.per_answer);
            let first = self
                .next
                .fetch_add(u32::try_from(n).expect("n"), Ordering::Relaxed);
            let questions: Vec<Value> = (first..first + u32::try_from(n).expect("n"))
                .map(|i| {
                    serde_json::json!({
                        "text": format!("Soal {i}"),
                        "options": ["a", "b", "c"],
                        "answer_index": 0
                    })
                })
                .collect();
            answer(
                &serde_json::json!({ "questions": questions }).to_string(),
                1,
                1,
            )
        }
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

    const QUESTIONS: &str = r#"{"questions":[{"text":"Soal","options":["a","b","c"],"answer_index":1},{"text":"Soal lain","options":["a","b","c"],"answer_index":0}]}"#;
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
        assert_eq!(set.drafts.len(), 2);
        assert_eq!(provider.calls(), 1);
        assert_eq!(
            meter.total(),
            Usage {
                input_tokens: 100,
                output_tokens: 40
            }
        );
        let seen = provider.seen.lock().expect("lock");
        assert_eq!(seen[0].0, "soal-pg-v3");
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

        // Two answers with nothing in them, then the top-up round asks
        // once more (again twice) before giving up.
        let provider = Scripted::new(vec![
            answer("bukan json", 1, 1),
            answer(r#"{"questions":[]}"#, 1, 1),
            answer("lagi bukan json", 1, 1),
            answer("[]", 1, 1),
            answer(QUESTIONS, 1, 1),
        ]);
        let result = generate_questions(&provider, &params(), settings(), &meter).await;
        assert_eq!(result, Err(CallFailure::InvalidOutput));
        assert_eq!(provider.calls(), 4);
    }

    #[tokio::test]
    async fn a_cut_off_answer_gets_a_larger_cap_without_using_the_schema_retry() {
        let provider = Scripted::new(vec![
            cut_off(""),
            cut_off(r#"{"questions":[{"text":"te"#),
            answer(QUESTIONS, 1, 1),
        ]);
        let meter = UsageMeter::default();
        let set = generate_questions(&provider, &params(), settings(), &meter)
            .await
            .expect("valid");
        assert_eq!(set.drafts.len(), 2);
        let caps: Vec<u32> = provider
            .seen
            .lock()
            .expect("lock")
            .iter()
            .map(|s| s.2)
            .collect();
        let start = generate_max_tokens(2, 3);
        assert_eq!(caps, [start, start * 2, start * 4]);
    }

    #[tokio::test]
    async fn an_answer_cut_off_at_the_ceiling_fails_as_truncated() {
        let memory = ModeMemory::default();
        memory.raise_floor(GENERATE_MAX_TOKENS_CAP);
        let settings = CallSettings {
            mode: &memory,
            ..settings()
        };
        // The schema retry and the top-up round each try once more.
        let provider = Scripted::new(vec![cut_off(""), cut_off(""), cut_off(""), cut_off("")]);
        let result =
            generate_questions(&provider, &params(), settings, &UsageMeter::default()).await;
        assert_eq!(result, Err(CallFailure::Truncated));
        assert_eq!(provider.calls(), 4);
    }

    #[tokio::test]
    async fn salvaged_questions_count_and_the_rest_comes_from_a_top_up() {
        let salvage = r#"{"questions":[{"text":"Soal satu","options":["a","b","c"],"answer_index":0},{"text":"Soal du"#;
        let second =
            r#"{"questions":[{"text":"Soal dua","options":["a","b","c"],"answer_index":2}]}"#;
        let provider = Scripted::new(vec![cut_off(salvage), answer(second, 1, 1)]);
        let settings = settings();
        let set = generate_questions(&provider, &params(), settings, &UsageMeter::default())
            .await
            .expect("valid");
        let bodies: Vec<&str> = set.drafts.iter().map(|d| d.body.as_str()).collect();
        assert_eq!(bodies, ["Soal satu", "Soal dua"]);
        // The top-up started from the raised cap.
        let caps: Vec<u32> = provider
            .seen
            .lock()
            .expect("lock")
            .iter()
            .map(|s| s.2)
            .collect();
        assert_eq!(caps[1], generate_max_tokens(2, 3) * 2);
        assert!(
            provider.seen.lock().expect("lock")[1]
                .1
                .starts_with("Buat 1 soal")
        );
    }

    #[tokio::test]
    async fn fewer_questions_than_asked_is_still_a_success() {
        let provider = Counting::new(3);
        let request = GenerateParams {
            question_count: 12,
            include_figures: false,
            ..params()
        };
        let set = generate_questions(&provider, &request, settings(), &UsageMeter::default())
            .await
            .expect("valid");
        // Batches of 5, 5, 2 answered 3, 3, 2; the top-up asks for 4 in one
        // batch and gets 3.
        assert_eq!(set.drafts.len(), 11);
        let asked: Vec<usize> = provider
            .calls
            .lock()
            .expect("lock")
            .iter()
            .map(|c| c.0)
            .collect();
        assert_eq!(asked, [5, 5, 2, 4]);
    }

    #[tokio::test]
    async fn large_requests_are_split_into_batches_without_twins() {
        let provider = Counting::new(50);
        let request = GenerateParams {
            question_count: 23,
            include_figures: false,
            ..params()
        };
        let set = generate_questions(&provider, &request, settings(), &UsageMeter::default())
            .await
            .expect("valid");
        assert_eq!(set.drafts.len(), 23);
        let calls = provider.calls.lock().expect("lock").clone();
        assert_eq!(
            calls.iter().map(|c| c.0).collect::<Vec<_>>(),
            [5, 5, 5, 5, 3]
        );
        assert!(calls.iter().all(|c| c.1 <= generate_max_tokens(5, 3)));
    }

    #[tokio::test]
    async fn a_learned_model_limit_caps_later_calls() {
        let memory = ModeMemory::default();
        memory.learn_ceiling(2_000);
        assert_eq!(memory.cap_for(generate_max_tokens(5, 4)), 2_000);
        memory.raise_floor(30_000);
        assert_eq!(memory.cap_for(1_000), 2_000);
        memory.learn_ceiling(8_000);
        assert_eq!(memory.ceiling(), 2_000);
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

    /// Renders every diagram to a key, except those containing `gagal`.
    #[derive(Default)]
    struct Recorded {
        seen: Mutex<Vec<String>>,
    }

    impl FigureRenderer for Recorded {
        fn render<'a>(
            &'a self,
            svg: &'a str,
        ) -> Pin<Box<dyn Future<Output = Option<String>> + Send + 'a>> {
            Box::pin(async move {
                let mut seen = self.seen.lock().expect("lock");
                seen.push(svg.to_owned());
                (!svg.contains("gagal"))
                    .then(|| format!("questions/gambar-{}/full.webp", seen.len()))
            })
        }
    }

    fn svg(label: &str) -> String {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="5" height="5"/><text>{label}</text></svg>"#
        )
    }

    fn figure_question(number: u32, figure: Option<&str>) -> Value {
        serde_json::json!({
            "text": format!("Soal bergambar {number}"),
            "options": ["a", "b", "c"],
            "answer_index": 0,
            "figure_svg": figure,
        })
    }

    fn figure_answer(items: Vec<Value>) -> Result<GenerateOutput, GenerateError> {
        answer(
            &serde_json::json!({ "questions": items }).to_string(),
            10,
            10,
        )
    }

    fn figure_params() -> GenerateParams {
        GenerateParams {
            include_figures: true,
            ..params()
        }
    }

    #[tokio::test]
    async fn a_checked_diagram_becomes_an_image_key_and_the_svg_is_gone() {
        let renderer = Recorded::default();
        let settings = CallSettings {
            figures: &renderer,
            ..settings()
        };
        let provider = Scripted::new(vec![figure_answer(vec![
            figure_question(1, Some(&svg("alas"))),
            figure_question(2, None),
        ])]);
        let check = generate_questions(
            &provider,
            &figure_params(),
            settings,
            &UsageMeter::default(),
        )
        .await
        .expect("drafts");
        assert_eq!(check.drafts.len(), 2);
        assert_eq!(
            check.drafts[0].image_key.as_deref(),
            Some("questions/gambar-1/full.webp")
        );
        assert_eq!(check.drafts[1].image_key, None);
        assert!(check.drafts.iter().all(|draft| draft.figure_svg.is_none()));
        assert_eq!(check.discarded, 0);
        assert_eq!(renderer.seen.lock().expect("lock").len(), 1);
        // The request asked for the figure field and the larger cap.
        let seen = provider.seen.lock().expect("lock");
        assert!(seen[0].1.contains("figure_svg"));
        assert_eq!(seen[0].2, generate_cap(2, 3, true));
        assert!(seen[0].2 > generate_max_tokens(2, 3));
    }

    #[tokio::test]
    async fn a_question_whose_diagram_fails_is_dropped_and_replaced() {
        let renderer = Recorded::default();
        let settings = CallSettings {
            figures: &renderer,
            ..settings()
        };
        let provider = Scripted::new(vec![
            figure_answer(vec![
                // Refused by the allowlist: never reaches the renderer.
                figure_question(1, Some("<svg><script/></svg>")),
                // Passes the allowlist, cannot be drawn.
                figure_question(2, Some(&svg("gagal"))),
            ]),
            // Nothing was kept, so the batch is asked once more.
            figure_answer(vec![
                figure_question(3, Some(&svg("baik"))),
                figure_question(4, Some(&svg("gagal lagi"))),
            ]),
            // The top-up round replaces the one still missing.
            figure_answer(vec![figure_question(5, None)]),
        ]);
        let check = generate_questions(
            &provider,
            &figure_params(),
            settings,
            &UsageMeter::default(),
        )
        .await
        .expect("drafts");
        let bodies: Vec<&str> = check.drafts.iter().map(|d| d.body.as_str()).collect();
        assert_eq!(bodies, ["Soal bergambar 3", "Soal bergambar 5"]);
        assert!(check.drafts[0].image_key.is_some());
        assert_eq!(check.discarded, 3);
        assert_eq!(
            check.reason_counts(),
            [("figure_invalid", 1), ("figure_render_failed", 2)]
        );
        assert_eq!(provider.calls(), 3);
        assert_eq!(renderer.seen.lock().expect("lock").len(), 3);
    }

    #[tokio::test]
    async fn a_diagram_nobody_asked_for_never_reaches_the_renderer() {
        let renderer = Recorded::default();
        let settings = CallSettings {
            figures: &renderer,
            ..settings()
        };
        let provider = Scripted::new(vec![
            figure_answer(vec![
                figure_question(1, Some(&svg("tidak diminta"))),
                figure_question(2, None),
            ]),
            figure_answer(vec![figure_question(3, None)]),
        ]);
        let check = generate_questions(&provider, &params(), settings, &UsageMeter::default())
            .await
            .expect("drafts");
        assert_eq!(check.drafts.len(), 2);
        assert!(check.drafts.iter().all(|draft| draft.image_key.is_none()));
        assert_eq!(check.reason_counts(), [("figure_invalid", 1)]);
        assert!(renderer.seen.lock().expect("lock").is_empty());
        let seen = provider.seen.lock().expect("lock");
        assert!(!seen[0].1.contains("figure_svg"));
        assert_eq!(seen[0].2, generate_max_tokens(2, 3));
    }
}
