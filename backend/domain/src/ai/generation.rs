//! Generate soal dengan AI (S18, ADR-22, ADR-23, `docs/TRD.md` 6.14): the
//! request parameters, the status machine of one `ai_generations` row, the
//! shape of the provider's answer, and the server-side draft check. Pure
//! rules only; prompts, HTTP, and the database live in the `api` crate.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use time::{Date, Duration, OffsetDateTime, Time, UtcOffset};
use utoipa::ToSchema;

use super::{ConnectionFailure, curriculum, figure};
use crate::{
    error::{DomainError, FieldError},
    rooms::question::{BODY_MAX_CHARS, OPTION_BODY_MAX_CHARS},
};

/// Version of the generate template + `soal-pg` schema, stored per request.
pub const PROMPT_VERSION: &str = "soal-pg-v3";
/// Version of the relevance template + schema.
pub const RELEVANCE_VERSION: &str = "relevansi-v1";

pub const QUESTION_COUNT_MIN: i64 = 1;
/// Highest limit a school can choose; also `maxItems` of `soal-pg-v3`.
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

/// Output cap of the relevance call. Only a ceiling: providers bill the
/// tokens actually used, and thinking or reasoning models spend part of the
/// cap before the answer starts (temuan 2026-12-09).
pub const RELEVANCE_MAX_TOKENS: u32 = 4_000;
/// Fixed part of the generate call's output cap; see [`generate_max_tokens`].
pub const GENERATE_BASE_TOKENS: u32 = 4_000;
/// Hard ceiling of every call, also after a cut-off answer doubled the cap.
pub const GENERATE_MAX_TOKENS_CAP: u32 = 32_000;
/// A cap the provider says is too large is never lowered below this.
pub const MIN_TOKEN_CAP: u32 = 1_024;
/// Questions asked for in one provider call. Larger requests are split, so
/// one answer stays short enough to finish within the call timeout.
pub const BATCH_SIZE: u32 = 5;
/// Calls of one request that run at the same time.
pub const BATCH_CONCURRENCY: usize = 3;
/// Extra rounds for questions still missing after the first round (dropped
/// by the check, duplicates, a cut-off answer, a failed batch).
pub const TOP_UP_ROUNDS: u32 = 1;
/// Transient provider failures are retried this many times.
pub const TRANSIENT_RETRIES: u32 = 2;
/// An answer without a single usable question is asked for once more. A
/// cut-off answer is retried with a larger cap instead and does not count.
pub const SCHEMA_RETRIES: u32 = 1;

pub const GRADE_MESSAGE: &str = "Pilih kelas.";
/// A request asks for diagrams while the super admin has not allowed them (K10).
pub const FIGURES_DISABLED_MESSAGE: &str = "Gambar soal belum diizinkan admin sekolah.";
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
    /// "Sertakan gambar bila perlu" (S20): AI boleh melampirkan satu diagram
    /// pada soal yang membutuhkannya. Hanya diterima bila `figures_available`
    /// di `ai-status`. Tidak dikirim = `false`.
    #[serde(default)]
    pub include_figures: bool,
}

/// The school's limit of questions per request: whole number 1–50.
pub fn validate_question_limit(value: i64) -> Result<i16, FieldError> {
    i16::try_from(value)
        .ok()
        .filter(|v| (QUESTION_COUNT_MIN..=QUESTION_COUNT_MAX).contains(&i64::from(*v)))
        .ok_or_else(|| FieldError::new("max_questions_per_request", QUESTION_LIMIT_MESSAGE))
}

/// Validates and normalises a request. `capacity_left` is how many questions
/// still fit in the room, `question_limit` the school's limit per request,
/// and `figures_enabled` the super admin's switch for diagrams (K10).
pub fn validate_params(
    mut params: GenerateParams,
    capacity_left: i64,
    question_limit: i16,
    figures_enabled: bool,
) -> Result<GenerateParams, DomainError> {
    let mut fields = Vec::new();
    if params.include_figures && !figures_enabled {
        fields.push(FieldError::new("include_figures", FIGURES_DISABLED_MESSAGE));
    }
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
    /// Every try of a provider call ran out of `AI_TIMEOUT_SECONDS`, or
    /// the whole request ran out of its own budget.
    Timeout,
    /// The answers kept stopping at the output cap, also at the ceiling, and
    /// not one question was complete.
    OutputTruncated,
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
            Self::OutputTruncated => "output_truncated",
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
            Self::OutputTruncated,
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
/// it. A missing `verdict` or `reason` fails deserialisation; fields the
/// schema does not know are ignored (temuan 2026-12-09: accept loosely,
/// validate what is used).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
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
/// index, so "exactly one correct option" is guaranteed by the shape. Built
/// by the tolerant parser in the `api` crate, one question at a time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiQuestion {
    pub text: String,
    pub options: Vec<String>,
    pub answer_index: i64,
    /// The diagram of this question as SVG text, or none (S20).
    #[serde(default)]
    pub figure_svg: Option<String>,
}

/// The provider's whole answer to the generate prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
    /// Kunci gambar soal hasil raster server (S20); tidak ada = tanpa gambar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_key: Option<String>,
    /// The diagram as the model wrote it, already through
    /// [`figure::check_svg`] and waiting to be rasterized. Never serialized:
    /// the SVG is neither stored nor sent to a browser (ADR-26).
    #[serde(skip)]
    #[schema(ignore)]
    pub figure_svg: Option<String>,
}

/// Why one question of an answer was dropped. The labels are fixed, so they
/// can be logged without any of the question's text (temuan 2026-12-09, J).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DiscardReason {
    /// Empty question text or an empty option.
    Empty,
    /// Question or option over the length limit.
    TooLong,
    /// Not exactly `option_count` options.
    OptionsCount,
    /// `answer_index` outside the options.
    AnswerIndex,
    /// Two options with the same text (K3).
    DuplicateOption,
    /// LaTeX that nothing can render while S17 is postponed.
    Latex,
    /// The same question as one already kept (another batch, a top-up).
    DuplicateQuestion,
    /// An item of the answer that is not a question object at all: no text,
    /// options that are not text, or an `answer_index` that is not a whole
    /// number.
    Malformed,
    /// A diagram that fails [`figure::check_svg`], or a diagram on a request
    /// that did not ask for one (S20). The question goes with it (K12).
    FigureInvalid,
    /// A diagram that passed the check but could not be rasterized or stored.
    FigureRenderFailed,
}

impl DiscardReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::TooLong => "too_long",
            Self::OptionsCount => "options_count",
            Self::AnswerIndex => "answer_index",
            Self::DuplicateOption => "duplicate_option",
            Self::Latex => "latex",
            Self::DuplicateQuestion => "duplicate_question",
            Self::Malformed => "malformed",
            Self::FigureInvalid => "figure_invalid",
            Self::FigureRenderFailed => "figure_render_failed",
        }
    }
}

/// Outcome of [`check_drafts`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DraftCheck {
    pub drafts: Vec<Draft>,
    /// Questions dropped for breaking a rule (FR-94).
    pub discarded: usize,
    /// One entry per dropped question, for the log.
    pub reasons: Vec<DiscardReason>,
}

impl DraftCheck {
    /// Adds the drafts of another answer, dropping questions already kept
    /// and anything beyond `limit`. Surplus is not counted as discarded.
    pub fn merge(&mut self, other: Self, limit: usize) {
        self.discarded += other.discarded;
        self.reasons.extend(other.reasons);
        for draft in other.drafts {
            if self.drafts.len() >= limit {
                break;
            }
            let key = normalized(&draft.body);
            if self.drafts.iter().any(|kept| normalized(&kept.body) == key) {
                self.discarded += 1;
                self.reasons.push(DiscardReason::DuplicateQuestion);
            } else {
                self.drafts.push(draft);
            }
        }
    }

    /// Dropped questions per reason, in a fixed order: `(label, count)`.
    pub fn reason_counts(&self) -> Vec<(&'static str, usize)> {
        let mut sorted = self.reasons.clone();
        sorted.sort_unstable();
        let mut counts: Vec<(&'static str, usize)> = Vec::new();
        for reason in sorted {
            match counts.last_mut() {
                Some((label, count)) if *label == reason.as_str() => *count += 1,
                _ => counts.push((reason.as_str(), 1)),
            }
        }
        counts
    }
}

/// LaTeX commands a model reaches for when it writes formulas. A backslash
/// followed by anything else (`\n` in code, `C:\Users` in a path) is text.
const LATEX_COMMANDS: [&str; 40] = [
    "frac", "dfrac", "tfrac", "sqrt", "times", "cdot", "div", "pm", "mp", "le", "leq", "ge", "geq",
    "neq", "ne", "approx", "equiv", "infty", "pi", "alpha", "beta", "gamma", "theta", "lambda",
    "mu", "sigma", "omega", "Delta", "sum", "int", "lim", "log", "sin", "cos", "tan", "left",
    "right", "mathrm", "text", "circ",
];

/// LaTeX that cannot be rendered while S17 is postponed: `\(` / `\[`
/// delimiters, a known math command, or a `$…$` pair whose content looks like
/// math. Code (`\n`, `printf("%d\n")`), paths (`C:\Users`), and prices or
/// shell variables (`$5`, `$x dan $y`) are ordinary text (temuan 2026-12-09, K).
fn has_latex(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if *c != '\\' {
            continue;
        }
        let rest = &chars[i + 1..];
        if matches!(rest.first(), Some('(' | '[')) {
            return true;
        }
        let word: String = rest
            .iter()
            .take_while(|c| c.is_ascii_alphabetic())
            .collect();
        let boundary = rest
            .get(word.len())
            .is_none_or(|next| !next.is_ascii_alphanumeric());
        if boundary && LATEX_COMMANDS.contains(&word.as_str()) {
            return true;
        }
    }
    // `$…$` with math inside: a caret, an underscore, braces, or a backslash.
    let parts: Vec<&str> = text.split('$').collect();
    parts
        .iter()
        .enumerate()
        // Odd parts sit between two dollars; the last part has no closing one.
        .filter(|(index, _)| index % 2 == 1 && index + 1 < parts.len())
        .any(|(_, inner)| inner.contains(['^', '_', '{', '}', '\\']))
}

/// Characters nobody can see but that change what is shown or stored:
/// control characters other than line breaks and tabs (NUL cannot even be
/// stored as jsonb) and the Unicode direction overrides.
fn is_hidden_char(c: char) -> bool {
    (c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        || matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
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

/// One question as a draft, or the rule it breaks. Hidden characters are
/// removed rather than dropping the question. A diagram that is not allowed
/// takes its question with it: a question that points at a picture nobody
/// can see is worse than one question fewer (K12).
fn to_draft(
    question: &AiQuestion,
    option_count: usize,
    include_figures: bool,
) -> Result<Draft, DiscardReason> {
    let body = without_hidden_chars(question.text.trim());
    let body = body.trim();
    if body.is_empty() {
        return Err(DiscardReason::Empty);
    }
    if body.chars().count() > BODY_MAX_CHARS {
        return Err(DiscardReason::TooLong);
    }
    if has_latex(body) {
        return Err(DiscardReason::Latex);
    }
    if question.options.len() != option_count {
        return Err(DiscardReason::OptionsCount);
    }
    let answer = usize::try_from(question.answer_index)
        .ok()
        .filter(|i| *i < option_count)
        .ok_or(DiscardReason::AnswerIndex)?;
    let mut seen = HashSet::new();
    let mut options = Vec::with_capacity(option_count);
    for (index, option) in question.options.iter().enumerate() {
        let text = without_hidden_chars(option.trim());
        let text = text.trim();
        if text.is_empty() {
            return Err(DiscardReason::Empty);
        }
        if text.chars().count() > OPTION_BODY_MAX_CHARS {
            return Err(DiscardReason::TooLong);
        }
        if has_latex(text) {
            return Err(DiscardReason::Latex);
        }
        // K3: twin options are refused for AI drafts only.
        if !seen.insert(normalized(text)) {
            return Err(DiscardReason::DuplicateOption);
        }
        options.push(DraftOption {
            body: text.to_owned(),
            is_correct: index == answer,
        });
    }
    // An empty string is how some models write "no diagram".
    let figure_svg = match question.figure_svg.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(_) if !include_figures => return Err(DiscardReason::FigureInvalid),
        Some(svg) => {
            figure::check_svg(svg).map_err(|_| DiscardReason::FigureInvalid)?;
            Some(svg.to_owned())
        }
    };
    Ok(Draft {
        body: body.to_owned(),
        options,
        image_key: None,
        figure_svg,
    })
}

/// Step 5 of `docs/TRD.md` 6.14: surplus questions are cut, every remaining
/// one is checked on its own, and `answer_index` becomes `is_correct`.
/// Questions repeated inside the answer count as duplicates. A kept draft may
/// still carry `figure_svg`: the caller rasterizes it or drops the question.
pub fn check_drafts(
    set: &AiQuestionSet,
    option_count: usize,
    question_count: usize,
    include_figures: bool,
) -> DraftCheck {
    let mut check = DraftCheck::default();
    for question in &set.questions {
        if check.drafts.len() >= question_count {
            break;
        }
        match to_draft(question, option_count, include_figures) {
            Ok(draft) => check.merge(
                DraftCheck {
                    drafts: vec![draft],
                    ..DraftCheck::default()
                },
                question_count,
            ),
            Err(reason) => {
                check.discarded += 1;
                check.reasons.push(reason);
            }
        }
    }
    check
}

/// Output cap of one generate call: a fixed allowance for thinking or
/// reasoning plus a generous budget per question. Only a ceiling: providers
/// bill the tokens used, and cost is held by the daily quota and the
/// question limit (temuan 2026-12-09, A).
pub fn generate_max_tokens(question_count: u32, option_count: u32) -> u32 {
    const PER_QUESTION: u32 = 500;
    const PER_OPTION: u32 = 50;
    let per_question = PER_QUESTION.saturating_add(PER_OPTION.saturating_mul(option_count));
    GENERATE_BASE_TOKENS
        .saturating_add(question_count.saturating_mul(per_question))
        .min(GENERATE_MAX_TOKENS_CAP)
}

/// Extra output allowance per question when diagrams are asked for (K15):
/// an SVG is several times longer than the question it belongs to.
pub const FIGURE_TOKENS_PER_QUESTION: u32 = 2_500;

/// [`generate_max_tokens`] plus the diagram allowance, under the same ceiling.
pub fn generate_cap(question_count: u32, option_count: u32, include_figures: bool) -> u32 {
    let base = generate_max_tokens(question_count, option_count);
    if include_figures {
        base.saturating_add(question_count.saturating_mul(FIGURE_TOKENS_PER_QUESTION))
            .min(GENERATE_MAX_TOKENS_CAP)
    } else {
        base
    }
}

/// The cap for the next try after an answer stopped at `current`.
pub fn escalated_cap(current: u32) -> u32 {
    current.saturating_mul(2).min(GENERATE_MAX_TOKENS_CAP)
}

/// How a request of `question_count` questions is split into calls.
pub fn batch_sizes(question_count: u32) -> Vec<u32> {
    let mut left = question_count;
    let mut sizes = Vec::new();
    while left > 0 {
        let size = left.min(BATCH_SIZE);
        sizes.push(size);
        left -= size;
    }
    sizes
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
            include_figures: false,
        }
    }

    fn field_names(err: &DomainError) -> Vec<&str> {
        err.fields.iter().map(|f| f.field.as_str()).collect()
    }

    #[test]
    fn valid_params_pass_and_topic_is_normalised() {
        let mut input = params();
        input.topic = "  Bab 3\n  SPLDV \t eliminasi ".to_owned();
        let out = validate_params(input, 100, QUESTION_LIMIT_DEFAULT, false).expect("valid");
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
        let err = validate_params(input, 100, QUESTION_LIMIT_DEFAULT, false).expect_err("invalid");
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
        assert!(validate_params(input.clone(), 100, QUESTION_LIMIT_DEFAULT, false).is_ok());
        input.topic.push('é');
        let err = validate_params(input, 100, QUESTION_LIMIT_DEFAULT, false).expect_err("too long");
        assert_eq!(err.fields[0].message, TOPIC_TOO_LONG_MESSAGE);
    }

    #[test]
    fn question_count_follows_the_school_limit() {
        let mut input = params();
        input.question_count = 31;
        let err = validate_params(input.clone(), 100, 30, false).expect_err("over the default");
        assert_eq!(err.fields[0].message, "Isi antara 1 dan 30");
        assert!(validate_params(input.clone(), 100, 50, false).is_ok());
        input.question_count = 50;
        assert!(validate_params(input.clone(), 100, 50, false).is_ok());
        input.question_count = 11;
        let err = validate_params(input.clone(), 100, 10, false).expect_err("over a lowered limit");
        assert_eq!(err.fields[0].field, "question_count");
        assert_eq!(err.fields[0].message, "Isi antara 1 dan 10");
        // A stored limit above the schema ceiling can never widen the request.
        input.question_count = 51;
        assert!(validate_params(input, 100, i16::MAX, false).is_err());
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
        let err = validate_params(input.clone(), 5, QUESTION_LIMIT_DEFAULT, false)
            .expect_err("over capacity");
        assert_eq!(err.fields[0].message, "Isi antara 1 dan 5");
        input.question_count = 5;
        assert!(validate_params(input.clone(), 5, QUESTION_LIMIT_DEFAULT, false).is_ok());
        let err = validate_params(input, 0, QUESTION_LIMIT_DEFAULT, false).expect_err("full room");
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
            GenerationErrorCode::OutputTruncated,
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
            figure_svg: None,
        }
    }

    fn set(questions: Vec<AiQuestion>) -> AiQuestionSet {
        AiQuestionSet { questions }
    }

    #[test]
    fn answer_index_becomes_exactly_one_correct_option() {
        let input = set(vec![question(" 2 + 2 = … ", &["3", " 4 ", "5", "6"], 1)]);
        let out = check_drafts(&input, 4, 1, false);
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
            question("Soal baik", &["e", "f", "g", "h"], 1),
        ]);
        let out = check_drafts(&input, 4, 30, false);
        assert_eq!(out.drafts.len(), 1);
        assert_eq!(out.drafts[0].body, "Soal baik");
        assert_eq!(out.discarded, 12);
        assert_eq!(
            out.reason_counts(),
            [
                ("empty", 2),
                ("too_long", 2),
                ("options_count", 2),
                ("answer_index", 2),
                ("duplicate_option", 1),
                ("latex", 2),
                ("duplicate_question", 1),
            ]
        );
    }

    #[test]
    fn hidden_characters_are_removed_instead_of_dropping_the_question() {
        let input = set(vec![
            question("Karakter\u{0} nol", &["a", "b", "c", "d"], 0),
            question("Arah teks", &["a\u{202E}", "b", "c", "d"], 0),
        ]);
        let out = check_drafts(&input, 4, 30, false);
        assert_eq!(out.discarded, 0);
        assert_eq!(out.drafts[0].body, "Karakter nol");
        assert_eq!(out.drafts[1].options[0].body, "a");
    }

    #[test]
    fn drafts_of_several_answers_merge_without_twins_or_surplus() {
        let mut all = check_drafts(
            &set(vec![
                question("Ibu kota Indonesia?", &["a", "b", "c"], 0),
                question("Hasil 2 + 3?", &["4", "5", "6"], 1),
            ]),
            3,
            2,
            false,
        );
        let more = check_drafts(
            &set(vec![
                question("  ibu kota   INDONESIA? ", &["x", "y", "z"], 0),
                question("Planet terbesar?", &["a", "b", "c"], 2),
                question("Warna langit?", &["a", "b", "c"], 2),
            ]),
            3,
            3,
            false,
        );
        all.merge(more, 3);
        let bodies: Vec<&str> = all.drafts.iter().map(|d| d.body.as_str()).collect();
        assert_eq!(
            bodies,
            ["Ibu kota Indonesia?", "Hasil 2 + 3?", "Planet terbesar?"]
        );
        // The surplus "Warna langit?" is not a discarded question.
        assert_eq!(all.discarded, 1);
        assert_eq!(all.reason_counts(), [("duplicate_question", 1)]);
    }

    #[test]
    fn surplus_questions_are_cut_before_checking() {
        let input = set(vec![
            question("Satu", &["a", "b", "c"], 0),
            question("Dua", &["a", "b", "c"], 0),
            question("   ", &["a", "b", "c"], 0),
        ]);
        let out = check_drafts(&input, 3, 2, false);
        assert_eq!(out.drafts.len(), 2);
        assert_eq!(out.discarded, 0);
    }

    #[test]
    fn latex_is_detected_but_a_lone_dollar_is_text() {
        assert!(has_latex("Nilai $x^2$ adalah"));
        assert!(has_latex("Nilai $\\pi$"));
        assert!(has_latex("\\sqrt{9}"));
        assert!(has_latex("Hasil 3 \\times 4"));
        assert!(has_latex("\\(a+b\\)"));
        assert!(has_latex("\\[x\\]"));
        assert!(has_latex("\\frac{1}{2}"));
        assert!(!has_latex("Harga buku $5"));
        assert!(!has_latex("x² + √9 ≤ 10"));
        assert!(!has_latex("C:\\ 100%"));
    }

    /// Informatika and KKA questions quote code and paths (temuan 2026-12-09, K).
    #[test]
    fn code_paths_and_shell_variables_are_not_latex() {
        for text in [
            "Apa keluaran printf(\"%d\\n\", x)?",
            "File disimpan di C:\\Users\\siswa\\tugas.txt",
            "Perintah echo $x dan $y menampilkan apa?",
            "Harga $5 lalu naik menjadi $7",
            "Di Python, \\t berarti tab dan \\n baris baru",
            "Lambang \\textbackslash dipakai di LaTeX",
            "Variabel $HOME berisi folder pengguna",
        ] {
            assert!(!has_latex(text), "{text}");
        }
    }

    #[test]
    fn question_set_ignores_unknown_fields_but_needs_the_known_ones() {
        let ok = r#"{"questions":[{"text":"a","options":["x","y","z"],"answer_index":0}]}"#;
        assert!(serde_json::from_str::<AiQuestionSet>(ok).is_ok());
        let extra =
            r#"{"questions":[{"text":"a","options":["x"],"answer_index":0,"explanation":"e"}]}"#;
        assert!(serde_json::from_str::<AiQuestionSet>(extra).is_ok());
        for bad in [
            r#"{"questions":[{"text":"a","options":["x"]}]}"#,
            r#"{"questions":[{"text":"a","options":"x","answer_index":0}]}"#,
            r#"{"items":[]}"#,
            r#"[]"#,
        ] {
            assert!(serde_json::from_str::<AiQuestionSet>(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn relevance_output_needs_its_fields_and_limits() {
        let ok =
            r#"{"verdict":"partial","reason":"Sebagian materi kelas 9","suggestions":["SPLDV"]}"#;
        let parsed: RelevanceOutput = serde_json::from_str(ok).expect("valid");
        assert_eq!(parsed.verdict, Verdict::Partial);
        assert!(parsed.validate().is_ok());
        for bad in [
            r#"{"verdict":"maybe","reason":"r","suggestions":[]}"#,
            r#"{"verdict":"relevant","suggestions":[]}"#,
            r#"{"verdict":"relevant","reason":"r","suggestions":null}"#,
        ] {
            assert!(
                serde_json::from_str::<RelevanceOutput>(bad).is_err(),
                "{bad}"
            );
        }
        let scored: RelevanceOutput = serde_json::from_str(
            r#"{"verdict":"relevant","reason":"r","suggestions":[],"score":1}"#,
        )
        .expect("unknown fields are ignored");
        assert_eq!(scored.verdict, Verdict::Relevant);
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
    fn max_tokens_is_a_loose_ceiling_that_grows_with_the_request() {
        assert_eq!(generate_max_tokens(1, 4), GENERATE_BASE_TOKENS + 700);
        assert_eq!(generate_max_tokens(5, 4), GENERATE_BASE_TOKENS + 3_500);
        assert!(generate_max_tokens(5, 5) > generate_max_tokens(5, 3));
        // The production incident: 10 hard questions stopped at 4 700 tokens.
        assert!(generate_max_tokens(10, 4) >= 10_000);
        assert_eq!(
            generate_max_tokens(u32::MAX, u32::MAX),
            GENERATE_MAX_TOKENS_CAP
        );
    }

    #[test]
    fn a_cut_off_answer_doubles_the_cap_up_to_the_ceiling() {
        assert_eq!(escalated_cap(7_500), 15_000);
        assert_eq!(escalated_cap(20_000), GENERATE_MAX_TOKENS_CAP);
        assert_eq!(
            escalated_cap(GENERATE_MAX_TOKENS_CAP),
            GENERATE_MAX_TOKENS_CAP
        );
    }

    #[test]
    fn requests_are_split_into_batches() {
        assert_eq!(batch_sizes(1), [1]);
        assert_eq!(batch_sizes(5), [5]);
        assert_eq!(batch_sizes(10), [5, 5]);
        assert_eq!(batch_sizes(12), [5, 5, 2]);
        assert_eq!(batch_sizes(50).len(), 10);
        assert!(batch_sizes(0).is_empty());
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

    const SQUARE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><rect x="10" y="10" width="80" height="80" fill="none" stroke="black"/></svg>"#;

    fn with_figure(text: &str, svg: &str) -> AiQuestion {
        AiQuestion {
            figure_svg: Some(svg.to_owned()),
            ..question(text, &["a", "b", "c"], 0)
        }
    }

    #[test]
    fn a_request_for_figures_needs_the_admin_switch() {
        let input = GenerateParams {
            include_figures: true,
            ..params()
        };
        let err = validate_params(input.clone(), 100, QUESTION_LIMIT_DEFAULT, false)
            .expect_err("switch is off");
        assert_eq!(field_names(&err), ["include_figures"]);
        let out = validate_params(input, 100, QUESTION_LIMIT_DEFAULT, true).expect("switch is on");
        assert!(out.include_figures);
        // Without the choice the switch does not matter.
        assert!(validate_params(params(), 100, QUESTION_LIMIT_DEFAULT, true).is_ok());
    }

    #[test]
    fn stored_params_without_the_figure_choice_still_parse() {
        let old = serde_json::json!({
            "level": "smp", "grade": 8, "subject": "Matematika",
            "topic": "Sistem persamaan linear dua variabel",
            "difficulty": "medium", "option_count": 4, "question_count": 10
        });
        let parsed: GenerateParams = serde_json::from_value(old).expect("old row");
        assert_eq!(parsed, params());
    }

    #[test]
    fn a_checked_figure_stays_on_the_draft_until_it_is_rasterized() {
        let input = set(vec![
            with_figure("Berapa luas persegi pada gambar?", SQUARE),
            question("Hasil 2 + 3?", &["4", "5", "6"], 1),
            // Models write "no figure" as null or as an empty string.
            with_figure("Planet terbesar?", "  "),
        ]);
        let out = check_drafts(&input, 3, 3, true);
        assert_eq!(out.discarded, 0);
        assert_eq!(out.drafts[0].figure_svg.as_deref(), Some(SQUARE));
        assert_eq!(out.drafts[0].image_key, None);
        assert_eq!(out.drafts[1].figure_svg, None);
        assert_eq!(out.drafts[2].figure_svg, None);
    }

    #[test]
    fn a_question_with_a_refused_figure_is_discarded() {
        let script = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><script>alert(1)</script></svg>"#;
        let input = set(vec![
            with_figure("Berapa besar sudut pada gambar?", script),
            with_figure("Berapa panjang sisi miring?", "bukan svg"),
            question("Hasil 2 + 3?", &["4", "5", "6"], 1),
        ]);
        let out = check_drafts(&input, 3, 3, true);
        assert_eq!(out.drafts.len(), 1);
        assert_eq!(out.drafts[0].body, "Hasil 2 + 3?");
        assert_eq!(out.discarded, 2);
        assert_eq!(out.reason_counts(), vec![("figure_invalid", 2)]);
    }

    #[test]
    fn a_figure_nobody_asked_for_discards_its_question() {
        let input = set(vec![
            with_figure("Berapa luas persegi pada gambar?", SQUARE),
            question("Hasil 2 + 3?", &["4", "5", "6"], 1),
        ]);
        let out = check_drafts(&input, 3, 2, false);
        assert_eq!(out.drafts.len(), 1);
        assert_eq!(out.reasons, vec![DiscardReason::FigureInvalid]);
    }

    #[test]
    fn the_svg_is_never_serialized_with_a_draft() {
        let draft = Draft {
            body: "Berapa luas persegi pada gambar?".to_owned(),
            options: vec![DraftOption {
                body: "64".to_owned(),
                is_correct: true,
            }],
            image_key: Some("questions/abc/full.webp".to_owned()),
            figure_svg: Some(SQUARE.to_owned()),
        };
        let stored = serde_json::to_value(&draft).expect("json");
        assert_eq!(stored["image_key"], "questions/abc/full.webp");
        assert!(stored.get("figure_svg").is_none());
        assert!(!stored.to_string().contains("svg"));
        // A draft without a picture is stored exactly as before S20.
        let plain = serde_json::to_value(Draft {
            image_key: None,
            figure_svg: None,
            ..draft
        })
        .expect("json");
        assert_eq!(
            plain,
            serde_json::json!({
                "body": "Berapa luas persegi pada gambar?",
                "options": [{ "body": "64", "is_correct": true }]
            })
        );
        let read: Draft = serde_json::from_value(plain).expect("old drafts parse");
        assert_eq!(read.image_key, None);
    }

    #[test]
    fn figures_raise_the_token_cap_under_the_same_ceiling() {
        assert_eq!(generate_cap(5, 4, false), generate_max_tokens(5, 4));
        assert_eq!(
            generate_cap(5, 4, true),
            generate_max_tokens(5, 4) + 5 * FIGURE_TOKENS_PER_QUESTION
        );
        assert_eq!(generate_cap(u32::MAX, 5, true), GENERATE_MAX_TOKENS_CAP);
    }
}
