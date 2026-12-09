//! Generate soal dengan AI (S18, ADR-22, ADR-23, `docs/TRD.md` 6.14): the
//! request parameters, the status machine of one `ai_generations` row, the
//! shape of the provider's answer, and the server-side draft check. Pure
//! rules only; prompts, HTTP, and the database live in the `api` crate.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use time::{Date, Duration, OffsetDateTime, Time, UtcOffset};
use utoipa::ToSchema;

use super::{ConnectionFailure, curriculum};
use crate::{
    error::{DomainError, FieldError},
    rooms::question::{BODY_MAX_CHARS, OPTION_BODY_MAX_CHARS},
};

/// Version of the generate template + `soal-pg` schema, stored per request.
pub const PROMPT_VERSION: &str = "soal-pg-v2";
/// Version of the relevance template + schema.
pub const RELEVANCE_VERSION: &str = "relevansi-v1";

pub const QUESTION_COUNT_MIN: i64 = 1;
/// Highest limit a school can choose; also `maxItems` of `soal-pg-v2`.
pub const QUESTION_COUNT_MAX: i64 = 50;
/// FR-89: questions per request when the super admin has not chosen.
pub const QUESTION_LIMIT_DEFAULT: i16 = 30;
pub const QUESTION_LIMIT_MESSAGE: &str = "Isi antara 1 dan 50";
/// AI drafts have 3–5 options (manual questions stay 2–5).
pub const OPTION_COUNT_MIN: i64 = 3;
pub const OPTION_COUNT_MAX: i64 = 5;
pub const TOPIC_MIN_CHARS: usize = 5;
pub const TOPIC_MAX_CHARS: usize = 500;
/// `relevansi-v1` limits.
pub const REASON_MAX_CHARS: usize = 500;
pub const SUGGESTIONS_MAX: usize = 3;
pub const SUGGESTION_MAX_CHARS: usize = 200;

/// Interval the client waits between polls (`poll_after_ms`).
pub const POLL_AFTER_MS: u32 = 2_000;
/// K8: drafts stay readable this long after the request finished.
pub const DRAFT_TTL: Duration = Duration::hours(24);
/// A "Sebagian relevan" warning the teacher never answers stops blocking
/// the one-request-per-teacher slot after this long.
pub const CONFIRMATION_TTL: Duration = Duration::minutes(10);

/// Extra output room for models that think before answering (thinking or
/// reasoning tokens count against the same cap). Billed only when used.
pub const THINKING_HEADROOM_TOKENS: u32 = 2_000;
/// Output cap of the relevance call: 400 for the answer plus the headroom.
pub const RELEVANCE_MAX_TOKENS: u32 = 400 + THINKING_HEADROOM_TOKENS;
/// Hard ceiling of the generate call, whatever the request asks for: the
/// largest request (50 questions, 5 options) plus the thinking headroom.
pub const GENERATE_MAX_TOKENS_CAP: u32 = 16_000;
/// Transient provider failures are retried this many times.
pub const TRANSIENT_RETRIES: u32 = 2;
/// An answer that does not match the schema is asked for once more.
pub const SCHEMA_RETRIES: u32 = 1;

pub const GRADE_MESSAGE: &str = "Pilih kelas.";
pub const SUBJECT_MESSAGE: &str = "Pilih mata pelajaran.";
pub const TOPIC_TOO_SHORT_MESSAGE: &str = "Isi bab atau subbab minimal 5 karakter.";
pub const TOPIC_TOO_LONG_MESSAGE: &str = "Bab atau subbab maksimal 500 karakter.";
pub const OPTION_COUNT_MESSAGE: &str = "Isi antara 3 dan 5";
pub const ROOM_FULL_MESSAGE: &str = "Room ini sudah penuh.";

/// School level. v1.3.0 only knows SMP; the field exists so other levels can
/// be added as data without changing the contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Smp,
}

impl Level {
    /// Text of the `{level}` template slot.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Smp => "SMP",
        }
    }

    /// Text of the `{curriculum}` template slot.
    pub const fn curriculum(self) -> &'static str {
        match self {
            Self::Smp => "nasional yang berlaku (Capaian Pembelajaran Fase D)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

impl Difficulty {
    /// Text of the `{difficulty}` template slot.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Easy => "mudah",
            Self::Medium => "sedang",
            Self::Hard => "sulit",
        }
    }
}

/// What the teacher fills in (FR-89). Stored as `ai_generations.params` and
/// the only request data ever sent to the provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct GenerateParams {
    pub level: Level,
    /// 7, 8, atau 9.
    #[schema(example = 8)]
    pub grade: i16,
    /// Salah satu nama di `subjects[]` dari `ai-status`.
    #[schema(example = "Matematika")]
    pub subject: String,
    /// Bab atau subbab, 5–500 karakter.
    #[schema(example = "Sistem persamaan linear dua variabel: metode substitusi")]
    pub topic: String,
    pub difficulty: Difficulty,
    /// 3–5.
    #[schema(example = 4)]
    pub option_count: i16,
    /// 1 sampai batas yang diatur sekolah (bawaan 30, paling tinggi 50),
    /// tidak melebihi sisa kapasitas room.
    #[schema(example = 10)]
    pub question_count: i16,
}

/// The school's limit of questions per request: whole number 1–50.
pub fn validate_question_limit(value: i64) -> Result<i16, FieldError> {
    i16::try_from(value)
        .ok()
        .filter(|v| (QUESTION_COUNT_MIN..=QUESTION_COUNT_MAX).contains(&i64::from(*v)))
        .ok_or_else(|| FieldError::new("max_questions_per_request", QUESTION_LIMIT_MESSAGE))
}

/// Validates and normalises a request. `capacity_left` is how many questions
/// still fit in the room, `question_limit` the school's limit per request.
pub fn validate_params(
    mut params: GenerateParams,
    capacity_left: i64,
    question_limit: i16,
) -> Result<GenerateParams, DomainError> {
    let mut fields = Vec::new();
    if !curriculum::SMP_GRADES.contains(&params.grade) {
        fields.push(FieldError::new("grade", GRADE_MESSAGE));
    }
    if !curriculum::is_curriculum_subject(&params.subject) {
        fields.push(FieldError::new("subject", SUBJECT_MESSAGE));
    }
    params.topic = params
        .topic
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let topic_chars = params.topic.chars().count();
    if topic_chars < TOPIC_MIN_CHARS {
        fields.push(FieldError::new("topic", TOPIC_TOO_SHORT_MESSAGE));
    } else if topic_chars > TOPIC_MAX_CHARS {
        fields.push(FieldError::new("topic", TOPIC_TOO_LONG_MESSAGE));
    }
    if !(OPTION_COUNT_MIN..=OPTION_COUNT_MAX).contains(&i64::from(params.option_count)) {
        fields.push(FieldError::new("option_count", OPTION_COUNT_MESSAGE));
    }
    let max_questions = i64::from(question_limit)
        .min(QUESTION_COUNT_MAX)
        .min(capacity_left);
    if max_questions < QUESTION_COUNT_MIN {
        fields.push(FieldError::new("question_count", ROOM_FULL_MESSAGE));
    } else if !(QUESTION_COUNT_MIN..=max_questions).contains(&i64::from(params.question_count)) {
        fields.push(FieldError::new(
            "question_count",
            format!("Isi antara {QUESTION_COUNT_MIN} dan {max_questions}"),
        ));
    }
    if fields.is_empty() {
        Ok(params)
    } else {
        Err(DomainError::validation(fields))
    }
}

/// `ai_generations.status` (text + CHECK in `0011_ai_assistant.sql`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum GenerationStatus {
    RelevanceCheck,
    AwaitingConfirmation,
    Generating,
    Succeeded,
    Blocked,
    Failed,
    Cancelled,
}

impl GenerationStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RelevanceCheck => "relevance_check",
            Self::AwaitingConfirmation => "awaiting_confirmation",
            Self::Generating => "generating",
            Self::Succeeded => "succeeded",
            Self::Blocked => "blocked",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [
            Self::RelevanceCheck,
            Self::AwaitingConfirmation,
            Self::Generating,
            Self::Succeeded,
            Self::Blocked,
            Self::Failed,
            Self::Cancelled,
        ]
        .into_iter()
        .find(|s| s.as_str() == value)
    }

    /// Still occupying the teacher's single running slot (FR-93).
    pub const fn is_running(self) -> bool {
        matches!(
            self,
            Self::RelevanceCheck | Self::AwaitingConfirmation | Self::Generating
        )
    }
}

/// Why a request ended without drafts (`error_code` of the polling DTO).
/// Fixed codes only: the provider's own error text never gets here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum GenerationErrorCode {
    /// The answer never matched the schema, or no draft passed the check.
    InvalidOutput,
    /// The provider refused or stayed unreachable after the retries.
    ProviderError,
    /// The school's AI configuration needs the super admin: key, balance,
    /// model name, or a model that refuses every request shape.
    ConfigError,
    /// `AI_TIMEOUT_SECONDS` passed.
    Timeout,
    /// The application restarted while the request was running.
    Interrupted,
    /// The teacher never answered the "Sebagian relevan" warning.
    ConfirmationExpired,
}

impl GenerationErrorCode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidOutput => "invalid_output",
            Self::ProviderError => "provider_error",
            Self::ConfigError => "config_error",
            Self::Timeout => "timeout",
            Self::Interrupted => "interrupted",
            Self::ConfirmationExpired => "confirmation_expired",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [
            Self::InvalidOutput,
            Self::ProviderError,
            Self::ConfigError,
            Self::Timeout,
            Self::Interrupted,
            Self::ConfirmationExpired,
        ]
        .into_iter()
        .find(|c| c.as_str() == value)
    }
}

/// Verdict of the relevance check (`relevansi-v1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Relevant,
    Partial,
    Irrelevant,
}

/// The provider's answer to the relevance prompt as `relevansi-v1` describes
/// it. Unknown fields and a missing `verdict` or `reason` fail
/// deserialisation.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelevanceOutput {
    pub verdict: Verdict,
    pub reason: String,
    /// Models leave this out now and then when they have nothing to suggest,
    /// although the schema requires it; absent means no suggestions.
    #[serde(default)]
    pub suggestions: Vec<String>,
}

/// The answer no longer has the shape the schema promises.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("jawaban provider tidak cocok dengan skema")]
pub struct SchemaMismatch;

impl RelevanceOutput {
    /// The value limits of `relevansi-v1` that serde cannot express.
    pub fn validate(self) -> Result<Self, SchemaMismatch> {
        let reason_chars = self.reason.chars().count();
        let reason_ok = !self.reason.trim().is_empty() && reason_chars <= REASON_MAX_CHARS;
        let suggestions_ok = self.suggestions.len() <= SUGGESTIONS_MAX
            && self
                .suggestions
                .iter()
                .all(|s| !s.trim().is_empty() && s.chars().count() <= SUGGESTION_MAX_CHARS);
        if reason_ok && suggestions_ok {
            Ok(self)
        } else {
            Err(SchemaMismatch)
        }
    }
}

/// Relevance result as stored in `ai_generations.relevance` and shown to the
/// teacher. Rendered as plain text by the client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Relevance {
    pub verdict: Verdict,
    /// Alasan singkat dari AI.
    pub reason: String,
    /// Paling banyak 3 saran topik.
    pub suggestions: Vec<String>,
    /// Kapan hasil ini diterima; awal hitungan 10 menit konfirmasi.
    #[serde(with = "time::serde::rfc3339")]
    pub decided_at: OffsetDateTime,
}

impl Relevance {
    pub fn new(output: RelevanceOutput, decided_at: OffsetDateTime) -> Self {
        Self {
            verdict: output.verdict,
            reason: without_hidden_chars(output.reason.trim()),
            suggestions: output
                .suggestions
                .iter()
                .map(|s| without_hidden_chars(s.trim()))
                .collect(),
            decided_at,
        }
    }

    /// `true` once an unanswered warning is older than [`CONFIRMATION_TTL`].
    pub fn confirmation_expired(&self, now: OffsetDateTime) -> bool {
        now - self.decided_at > CONFIRMATION_TTL
    }
}

/// One question in the provider's answer (`soal-pg-v2`). The key is a single
/// index, so "exactly one correct option" is guaranteed by the shape.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AiQuestion {
    pub text: String,
    pub options: Vec<String>,
    pub answer_index: i64,
}

/// The provider's whole answer to the generate prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AiQuestionSet {
    pub questions: Vec<AiQuestion>,
}

/// One option of a draft, already converted from `answer_index`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct DraftOption {
    pub body: String,
    pub is_correct: bool,
}

/// A draft question shown on the review screen. Teacher-only: it carries the
/// key. It becomes a question only through `questions/batch`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Draft {
    pub body: String,
    /// Tepat satu `is_correct`.
    pub options: Vec<DraftOption>,
}

/// Outcome of [`check_drafts`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftCheck {
    pub drafts: Vec<Draft>,
    /// Questions dropped for breaking a rule (FR-94).
    pub discarded: usize,
}

/// LaTeX delimiters or commands. S17 is postponed, so nothing can render
/// them: a pair of `$`, or a backslash starting a command or `\(` / `\[`.
/// A single `$` (a price) is ordinary text.
fn has_latex(text: &str) -> bool {
    if text.matches('$').count() >= 2 {
        return true;
    }
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\'
            && chars
                .peek()
                .is_some_and(|next| next.is_alphabetic() || matches!(next, '(' | '[' | ')' | ']'))
        {
            return true;
        }
    }
    false
}

/// Characters nobody can see but that change what is shown or stored:
/// control characters other than line breaks and tabs (NUL cannot even be
/// stored as jsonb) and the Unicode direction overrides.
fn is_hidden_char(c: char) -> bool {
    (c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        || matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

fn has_hidden_chars(text: &str) -> bool {
    text.chars().any(is_hidden_char)
}

fn without_hidden_chars(text: &str) -> String {
    text.chars().filter(|c| !is_hidden_char(*c)).collect()
}

fn normalized(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// `None` when the question breaks a rule.
fn to_draft(question: &AiQuestion, option_count: usize) -> Option<Draft> {
    let body = question.text.trim();
    if body.is_empty()
        || body.chars().count() > BODY_MAX_CHARS
        || has_latex(body)
        || has_hidden_chars(body)
    {
        return None;
    }
    if question.options.len() != option_count {
        return None;
    }
    let answer = usize::try_from(question.answer_index)
        .ok()
        .filter(|i| *i < option_count)?;
    let mut seen = HashSet::new();
    let mut options = Vec::with_capacity(option_count);
    for (index, option) in question.options.iter().enumerate() {
        let text = option.trim();
        if text.is_empty()
            || text.chars().count() > OPTION_BODY_MAX_CHARS
            || has_latex(text)
            || has_hidden_chars(text)
            // K3: twin options are refused for AI drafts only.
            || !seen.insert(normalized(text))
        {
            return None;
        }
        options.push(DraftOption {
            body: text.to_owned(),
            is_correct: index == answer,
        });
    }
    Some(Draft {
        body: body.to_owned(),
        options,
    })
}

/// Step 5 of `docs/TRD.md` 6.14: surplus questions are cut, every remaining
/// one is checked on its own, and `answer_index` becomes `is_correct`.
pub fn check_drafts(set: &AiQuestionSet, option_count: usize, question_count: usize) -> DraftCheck {
    let considered = set.questions.iter().take(question_count);
    let total = considered.len();
    let drafts: Vec<Draft> = considered
        .filter_map(|q| to_draft(q, option_count))
        .collect();
    DraftCheck {
        discarded: total - drafts.len(),
        drafts,
    }
}

/// Output cap of the generate call, so one request has a bounded cost: a
/// fixed overhead plus a per-question budget that grows with the options.
pub fn generate_max_tokens(question_count: u32, option_count: u32) -> u32 {
    const OVERHEAD: u32 = 300;
    const PER_QUESTION: u32 = 120;
    const PER_OPTION: u32 = 30;
    let per_question = PER_QUESTION.saturating_add(PER_OPTION.saturating_mul(option_count));
    OVERHEAD
        .saturating_add(THINKING_HEADROOM_TOKENS)
        .saturating_add(question_count.saturating_mul(per_question))
        .min(GENERATE_MAX_TOKENS_CAP)
}

/// How one failed provider call is treated (`docs/TRD.md` 6.14, Coba ulang).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureClass {
    /// Network trouble, 408, 429 without a billing marker, 5xx: retried.
    Transient,
    /// Key, balance, or model problem: never retried, and the feature
    /// becomes "Bermasalah" until the super admin tests the connection.
    Permanent(ConnectionFailure),
    /// The provider rejected this one request (400/422 without a known
    /// cause): never retried, and the configuration is not blamed.
    Rejected,
}

/// Classifies a non-success HTTP answer. The markers come from matching the
/// provider's error text, which is never stored or forwarded.
pub fn classify_failure(status: u16, billing: bool, auth: bool, model: bool) -> FailureClass {
    match status {
        402 => FailureClass::Permanent(ConnectionFailure::QuotaExceeded),
        429 if billing => FailureClass::Permanent(ConnectionFailure::QuotaExceeded),
        408 | 429 => FailureClass::Transient,
        500..=599 => FailureClass::Transient,
        400 | 403 | 422 if billing => FailureClass::Permanent(ConnectionFailure::QuotaExceeded),
        401 => FailureClass::Permanent(ConnectionFailure::InvalidKey),
        400 | 403 | 422 if auth => FailureClass::Permanent(ConnectionFailure::InvalidKey),
        400 | 404 | 422 if model => FailureClass::Permanent(ConnectionFailure::ModelNotFound),
        // A 403 or 404 without a known cause (content policy, region, a
        // wrong path) must not switch the feature off for the whole school.
        _ => FailureClass::Rejected,
    }
}

/// Wait before retry number `attempt` (1-based) of a transient failure:
/// 1 s, then 3 s; a `Retry-After` from the provider wins when it is longer,
/// up to 30 s.
pub fn retry_delay(attempt: u32, retry_after: Option<std::time::Duration>) -> std::time::Duration {
    const MAX_RETRY_AFTER: std::time::Duration = std::time::Duration::from_secs(30);
    let base = std::time::Duration::from_secs(if attempt <= 1 { 1 } else { 3 });
    retry_after.map_or(base, |hint| hint.min(MAX_RETRY_AFTER).max(base))
}

/// Start of the school's next calendar day: when the daily quota is back
/// (`AI_DAILY_LIMIT_REACHED.resets_at`, K4).
pub fn next_day_start(today: Date, offset: UtcOffset) -> OffsetDateTime {
    let next = today.next_day().unwrap_or(today);
    next.with_time(Time::MIDNIGHT).assume_offset(offset)
}

/// Start of the school's next calendar month
/// (`AI_MONTHLY_LIMIT_REACHED.resets_at`, K9).
pub fn next_month_start(today: Date, offset: UtcOffset) -> OffsetDateTime {
    let first = today.replace_day(1).unwrap_or(today);
    let days = i64::from(today.month().length(today.year()));
    let next = first.checked_add(Duration::days(days)).unwrap_or(first);
    next.with_time(Time::MIDNIGHT).assume_offset(offset)
}

/// When the drafts of a finished request stop being readable (K8).
pub fn drafts_expire_at(finished_at: OffsetDateTime) -> OffsetDateTime {
    finished_at + DRAFT_TTL
}

#[cfg(test)]
mod tests {
    use time::macros::{date, datetime, offset};

    use super::*;

    fn params() -> GenerateParams {
        GenerateParams {
            level: Level::Smp,
            grade: 8,
            subject: "Matematika".to_owned(),
            topic: "Sistem persamaan linear dua variabel".to_owned(),
            difficulty: Difficulty::Medium,
            option_count: 4,
            question_count: 10,
        }
    }

    fn field_names(err: &DomainError) -> Vec<&str> {
        err.fields.iter().map(|f| f.field.as_str()).collect()
    }

    #[test]
    fn valid_params_pass_and_topic_is_normalised() {
        let mut input = params();
        input.topic = "  Bab 3\n  SPLDV \t eliminasi ".to_owned();
        let out = validate_params(input, 100, QUESTION_LIMIT_DEFAULT).expect("valid");
        assert_eq!(out.topic, "Bab 3 SPLDV eliminasi");
    }

    #[test]
    fn every_invalid_field_is_reported() {
        let input = GenerateParams {
            grade: 10,
            subject: "Fisika".to_owned(),
            topic: "abc".to_owned(),
            option_count: 2,
            question_count: 31,
            ..params()
        };
        let err = validate_params(input, 100, QUESTION_LIMIT_DEFAULT).expect_err("invalid");
        assert_eq!(
            field_names(&err),
            [
                "grade",
                "subject",
                "topic",
                "option_count",
                "question_count"
            ]
        );
    }

    #[test]
    fn topic_length_is_counted_in_characters() {
        let mut input = params();
        input.topic = "é".repeat(TOPIC_MAX_CHARS);
        assert!(validate_params(input.clone(), 100, QUESTION_LIMIT_DEFAULT).is_ok());
        input.topic.push('é');
        let err = validate_params(input, 100, QUESTION_LIMIT_DEFAULT).expect_err("too long");
        assert_eq!(err.fields[0].message, TOPIC_TOO_LONG_MESSAGE);
    }

    #[test]
    fn question_count_follows_the_school_limit() {
        let mut input = params();
        input.question_count = 31;
        let err = validate_params(input.clone(), 100, 30).expect_err("over the default");
        assert_eq!(err.fields[0].message, "Isi antara 1 dan 30");
        assert!(validate_params(input.clone(), 100, 50).is_ok());
        input.question_count = 50;
        assert!(validate_params(input.clone(), 100, 50).is_ok());
        input.question_count = 11;
        let err = validate_params(input.clone(), 100, 10).expect_err("over a lowered limit");
        assert_eq!(err.fields[0].field, "question_count");
        assert_eq!(err.fields[0].message, "Isi antara 1 dan 10");
        // A stored limit above the schema ceiling can never widen the request.
        input.question_count = 51;
        assert!(validate_params(input, 100, i16::MAX).is_err());
    }

    #[test]
    fn question_limit_accepts_1_to_50_only() {
        assert_eq!(validate_question_limit(1), Ok(1));
        assert_eq!(validate_question_limit(50), Ok(50));
        for bad in [0, 51, -1, 1_000_000] {
            let err = validate_question_limit(bad).unwrap_err();
            assert_eq!(err.field, "max_questions_per_request");
            assert_eq!(err.message, QUESTION_LIMIT_MESSAGE);
        }
    }

    #[test]
    fn question_count_is_capped_by_room_capacity() {
        let mut input = params();
        input.question_count = 6;
        let err =
            validate_params(input.clone(), 5, QUESTION_LIMIT_DEFAULT).expect_err("over capacity");
        assert_eq!(err.fields[0].message, "Isi antara 1 dan 5");
        input.question_count = 5;
        assert!(validate_params(input.clone(), 5, QUESTION_LIMIT_DEFAULT).is_ok());
        let err = validate_params(input, 0, QUESTION_LIMIT_DEFAULT).expect_err("full room");
        assert_eq!(err.fields[0].message, ROOM_FULL_MESSAGE);
    }

    #[test]
    fn status_round_trips_and_knows_running_states() {
        for status in [
            GenerationStatus::RelevanceCheck,
            GenerationStatus::AwaitingConfirmation,
            GenerationStatus::Generating,
            GenerationStatus::Succeeded,
            GenerationStatus::Blocked,
            GenerationStatus::Failed,
            GenerationStatus::Cancelled,
        ] {
            assert_eq!(GenerationStatus::parse(status.as_str()), Some(status));
            let json = serde_json::to_string(&status).expect("json");
            assert_eq!(json, format!("\"{}\"", status.as_str()));
        }
        assert!(GenerationStatus::Generating.is_running());
        assert!(GenerationStatus::AwaitingConfirmation.is_running());
        assert!(!GenerationStatus::Succeeded.is_running());
        assert_eq!(GenerationStatus::parse("done"), None);
    }

    #[test]
    fn error_code_round_trips() {
        for code in [
            GenerationErrorCode::InvalidOutput,
            GenerationErrorCode::ProviderError,
            GenerationErrorCode::ConfigError,
            GenerationErrorCode::Timeout,
            GenerationErrorCode::Interrupted,
            GenerationErrorCode::ConfirmationExpired,
        ] {
            assert_eq!(GenerationErrorCode::parse(code.as_str()), Some(code));
            let json = serde_json::to_string(&code).expect("json");
            assert_eq!(json, format!("\"{}\"", code.as_str()));
        }
    }

    fn question(text: &str, options: &[&str], answer_index: i64) -> AiQuestion {
        AiQuestion {
            text: text.to_owned(),
            options: options.iter().map(|o| (*o).to_owned()).collect(),
            answer_index,
        }
    }

    fn set(questions: Vec<AiQuestion>) -> AiQuestionSet {
        AiQuestionSet { questions }
    }

    #[test]
    fn answer_index_becomes_exactly_one_correct_option() {
        let input = set(vec![question(" 2 + 2 = … ", &["3", " 4 ", "5", "6"], 1)]);
        let out = check_drafts(&input, 4, 1);
        assert_eq!(out.discarded, 0);
        assert_eq!(out.drafts[0].body, "2 + 2 = …");
        let flags: Vec<bool> = out.drafts[0].options.iter().map(|o| o.is_correct).collect();
        assert_eq!(flags, [false, true, false, false]);
        assert_eq!(out.drafts[0].options[1].body, "4");
    }

    #[test]
    fn broken_questions_are_discarded_one_by_one() {
        let long_body = "a".repeat(BODY_MAX_CHARS + 1);
        let long_option = "b".repeat(OPTION_BODY_MAX_CHARS + 1);
        let input = set(vec![
            question("Soal baik", &["a", "b", "c", "d"], 0),
            question("   ", &["a", "b", "c", "d"], 0),
            question(&long_body, &["a", "b", "c", "d"], 0),
            question("Tiga opsi", &["a", "b", "c"], 0),
            question("Lima opsi", &["a", "b", "c", "d", "e"], 0),
            question("Indeks terlalu besar", &["a", "b", "c", "d"], 4),
            question("Indeks negatif", &["a", "b", "c", "d"], -1),
            question("Opsi kosong", &["a", " ", "c", "d"], 0),
            question("Opsi panjang", &["a", &long_option, "c", "d"], 0),
            question("Opsi kembar", &["Jakarta", " jakarta ", "c", "d"], 0),
            question("Hitung $x^2$", &["a", "b", "c", "d"], 0),
            question("Pecahan", &["\\frac{1}{2}", "b", "c", "d"], 0),
            question("Karakter\u{0} nol", &["a", "b", "c", "d"], 0),
            question("Arah teks", &["a\u{202E}", "b", "c", "d"], 0),
        ]);
        let out = check_drafts(&input, 4, 30);
        assert_eq!(out.drafts.len(), 1);
        assert_eq!(out.drafts[0].body, "Soal baik");
        assert_eq!(out.discarded, 13);
    }

    #[test]
    fn surplus_questions_are_cut_before_checking() {
        let input = set(vec![
            question("Satu", &["a", "b", "c"], 0),
            question("Dua", &["a", "b", "c"], 0),
            question("   ", &["a", "b", "c"], 0),
        ]);
        let out = check_drafts(&input, 3, 2);
        assert_eq!(out.drafts.len(), 2);
        assert_eq!(out.discarded, 0);
    }

    #[test]
    fn latex_is_detected_but_a_lone_dollar_is_text() {
        assert!(has_latex("Nilai $x$ adalah"));
        assert!(has_latex("\\sqrt{9}"));
        assert!(has_latex("\\(a+b\\)"));
        assert!(!has_latex("Harga buku $5"));
        assert!(!has_latex("x² + √9 ≤ 10"));
        assert!(!has_latex("C:\\ 100%"));
    }

    #[test]
    fn question_set_rejects_unknown_and_missing_fields() {
        let ok = r#"{"questions":[{"text":"a","options":["x","y","z"],"answer_index":0}]}"#;
        assert!(serde_json::from_str::<AiQuestionSet>(ok).is_ok());
        for bad in [
            r#"{"questions":[{"text":"a","options":["x"],"answer_index":0,"explanation":"e"}]}"#,
            r#"{"questions":[{"text":"a","options":["x"]}]}"#,
            r#"{"questions":[{"text":"a","options":"x","answer_index":0}]}"#,
            r#"{"questions":[],"note":"n"}"#,
            r#"{"items":[]}"#,
            r#"[]"#,
        ] {
            assert!(serde_json::from_str::<AiQuestionSet>(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn relevance_output_is_strict() {
        let ok =
            r#"{"verdict":"partial","reason":"Sebagian materi kelas 9","suggestions":["SPLDV"]}"#;
        let parsed: RelevanceOutput = serde_json::from_str(ok).expect("valid");
        assert_eq!(parsed.verdict, Verdict::Partial);
        assert!(parsed.validate().is_ok());
        for bad in [
            r#"{"verdict":"maybe","reason":"r","suggestions":[]}"#,
            r#"{"verdict":"relevant","suggestions":[]}"#,
            r#"{"verdict":"relevant","reason":"r","suggestions":null}"#,
            r#"{"verdict":"relevant","reason":"r","suggestions":[],"score":1}"#,
        ] {
            assert!(
                serde_json::from_str::<RelevanceOutput>(bad).is_err(),
                "{bad}"
            );
        }
        // Absent `suggestions` reads as none (docs/TRD.md, catatan S18).
        let bare: RelevanceOutput =
            serde_json::from_str(r#"{"verdict":"relevant","reason":"r"}"#).expect("valid");
        assert!(bare.suggestions.is_empty());
        let output = |reason: &str, suggestions: Vec<String>| RelevanceOutput {
            verdict: Verdict::Relevant,
            reason: reason.to_owned(),
            suggestions,
        };
        assert!(output(" ", vec![]).validate().is_err());
        assert!(
            output(&"r".repeat(REASON_MAX_CHARS + 1), vec![])
                .validate()
                .is_err()
        );
        assert!(output("r", vec!["s".to_owned(); 4]).validate().is_err());
        assert!(
            output("r", vec!["s".repeat(SUGGESTION_MAX_CHARS + 1)])
                .validate()
                .is_err()
        );
        assert!(output("r", vec!["s".to_owned(); 3]).validate().is_ok());
    }

    #[test]
    fn confirmation_expires_after_ten_minutes() {
        let decided_at = datetime!(2026-11-28 03:00 UTC);
        let relevance = Relevance::new(
            RelevanceOutput {
                verdict: Verdict::Partial,
                reason: " alasan ".to_owned(),
                suggestions: vec![" saran ".to_owned()],
            },
            decided_at,
        );
        assert_eq!(relevance.reason, "alasan");
        assert_eq!(relevance.suggestions, ["saran"]);
        assert!(!relevance.confirmation_expired(decided_at + Duration::minutes(10)));
        assert!(
            relevance
                .confirmation_expired(decided_at + Duration::minutes(10) + Duration::seconds(1))
        );
    }

    #[test]
    fn max_tokens_grows_with_the_request_and_is_capped() {
        let base = 300 + THINKING_HEADROOM_TOKENS;
        assert_eq!(generate_max_tokens(1, 4), base + 240);
        assert_eq!(generate_max_tokens(10, 4), base + 2400);
        assert!(generate_max_tokens(10, 5) > generate_max_tokens(10, 3));
        assert_eq!(generate_max_tokens(30, 5), base + 30 * 270);
        // The largest request a school can allow, headroom included, still
        // fits under the cap.
        assert_eq!(generate_max_tokens(50, 5), base + 50 * 270);
        assert!(generate_max_tokens(50, 5) <= GENERATE_MAX_TOKENS_CAP);
        assert_eq!(
            generate_max_tokens(u32::MAX, u32::MAX),
            GENERATE_MAX_TOKENS_CAP
        );
    }

    #[test]
    fn failures_are_classified_per_the_retry_table() {
        use ConnectionFailure::{InvalidKey, ModelNotFound, QuotaExceeded};
        use FailureClass::{Permanent, Rejected, Transient};
        for (status, billing, auth, model, expected) in [
            (429, false, false, false, Transient),
            (429, true, false, false, Permanent(QuotaExceeded)),
            (402, false, false, false, Permanent(QuotaExceeded)),
            (408, false, false, false, Transient),
            (500, false, false, false, Transient),
            (503, false, false, false, Transient),
            (529, false, false, false, Transient),
            (401, false, false, false, Permanent(InvalidKey)),
            (403, false, true, false, Permanent(InvalidKey)),
            (403, false, false, false, Rejected),
            (403, true, false, false, Permanent(QuotaExceeded)),
            (400, false, true, false, Permanent(InvalidKey)),
            (400, true, false, false, Permanent(QuotaExceeded)),
            (404, false, false, true, Permanent(ModelNotFound)),
            (404, false, false, false, Rejected),
            (400, false, false, true, Permanent(ModelNotFound)),
            (400, false, false, false, Rejected),
            (422, false, false, false, Rejected),
            (418, false, false, false, Rejected),
        ] {
            assert_eq!(
                classify_failure(status, billing, auth, model),
                expected,
                "{status} billing={billing} auth={auth} model={model}"
            );
        }
    }

    #[test]
    fn retry_delay_grows_and_honours_retry_after() {
        use std::time::Duration as Std;
        assert_eq!(retry_delay(1, None), Std::from_secs(1));
        assert_eq!(retry_delay(2, None), Std::from_secs(3));
        assert_eq!(retry_delay(1, Some(Std::from_secs(7))), Std::from_secs(7));
        assert_eq!(retry_delay(2, Some(Std::from_secs(1))), Std::from_secs(3));
        assert_eq!(
            retry_delay(1, Some(Std::from_secs(600))),
            Std::from_secs(30)
        );
    }

    #[test]
    fn quota_resets_at_the_next_local_midnight() {
        let wib = offset!(+7);
        assert_eq!(
            next_day_start(date!(2026 - 11 - 28), wib),
            datetime!(2026-11-28 17:00 UTC)
        );
        assert_eq!(
            next_day_start(date!(2026 - 12 - 31), wib),
            datetime!(2026-12-31 17:00 UTC)
        );
    }

    #[test]
    fn monthly_limit_resets_at_the_next_local_month() {
        let wib = offset!(+7);
        assert_eq!(
            next_month_start(date!(2026 - 11 - 28), wib),
            datetime!(2026-11-30 17:00 UTC)
        );
        assert_eq!(
            next_month_start(date!(2026 - 12 - 01), wib),
            datetime!(2026-12-31 17:00 UTC)
        );
        assert_eq!(
            next_month_start(date!(2028 - 02 - 29), wib),
            datetime!(2028-02-29 17:00 UTC)
        );
    }

    #[test]
    fn drafts_expire_a_day_after_finishing() {
        let finished = datetime!(2026-11-28 03:00 UTC);
        assert_eq!(drafts_expire_at(finished), datetime!(2026-11-29 03:00 UTC));
    }
}
