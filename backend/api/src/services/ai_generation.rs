//! Generate soal dengan AI (S18, ADR-22, `docs/TRD.md` 5 and 6.14).
//!
//! A request is one `ai_generations` row. The handler only registers it;
//! a Tokio task then checks relevance, generates, and validates the drafts,
//! and the client polls. Nothing here ever writes a question: drafts become
//! questions only when the teacher saves them through `questions/batch`.
//!
//! Rules kept in this module:
//! - ownership: another teacher's room → 403, missing → 404 (never in handlers);
//! - quota: only `succeeded` counts (FR-92);
//! - one running request per teacher (FR-93), and a request always reaches a
//!   final status: a run that panics or cannot save its result is failed by
//!   a fallback write or, at the latest, by the stale-run sweep;
//! - no database connection is held while a provider call is pending;
//! - what leaves the server is the filled template only, and nothing a
//!   provider says about an error is stored, logged, or returned.

use std::{future::Future, pin::Pin, sync::Arc, time::Duration};

use boemi_domain::{
    ErrorCode,
    ai::{
        self, FeatureStatus, MonthlyLevel,
        generation::{
            self, CONFIRMATION_TTL, DRAFT_TTL, Draft, DraftCheck, GenerateParams,
            GenerationErrorCode, GenerationStatus, POLL_AFTER_MS, PROMPT_VERSION, Relevance,
            Verdict,
        },
    },
    rooms::ensure_questions_editable,
};
use boemi_infra::{
    ImageStore, SIGNED_URL_TTL_SECS,
    repos::{
        ai_config, ai_generation_images,
        ai_generations::{self, EndedRow, GenerationRow, NewGeneration, UsageDelta},
        ai_usage, audit, images, rooms,
    },
};
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{
    admin::now,
    ai::{parse_provider, status_of, stored_key, today},
    media,
    rooms::missing_or_forbidden,
};
use crate::{
    ai::{
        generate::{
            CallFailure, CallSettings, FigureRenderer, ModeMemory, UsageMeter, check_relevance,
            generate_questions,
        },
        pricing::effective_price,
        provider::{OutputMode, Usage},
    },
    error::ApiError,
    routes::teacher::ai_generations::{GenerationDraft, GenerationResponse},
    state::AppState,
};

const AUDIT_ENTITY: &str = "ai_generation";
const KIND_QUESTION_IMAGE: &str = media::KIND_QUESTION;
const AUDIT_FINISHED: &str = "ai.generation_finished";
const NOT_FOUND_MESSAGE: &str = "Permintaan buat soal tidak ditemukan";
/// How often the final write of a run is tried before the fallback.
const SETTLE_ATTEMPTS: u32 = 3;
/// A running row older than the run budget plus this, with no task working
/// on it, is stale.
const STALE_MARGIN: Duration = Duration::from_secs(60);

/// Where a background run starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// A fresh request: relevance first.
    Relevance,
    /// After the teacher confirmed a "Sebagian relevan" warning.
    Generate,
}

impl Phase {
    /// The status a row must still have for this run to make sense.
    const fn expected_status(self) -> GenerationStatus {
        match self {
            Self::Relevance => GenerationStatus::RelevanceCheck,
            Self::Generate => GenerationStatus::Generating,
        }
    }
}

/// How one background run ended.
#[derive(Debug)]
enum Outcome {
    /// Waiting for the teacher's confirmation; another run continues later.
    Parked,
    /// Another transition (cancel, expiry) already ended the request.
    Superseded,
    Blocked(Relevance),
    Succeeded(DraftCheck),
    Failed(GenerationErrorCode),
    Cancelled,
}

fn internal(context: &'static str) -> ApiError {
    tracing::error!(context, "data ai_generations tidak bisa dibaca");
    ApiError::new(ErrorCode::InternalError)
}

fn count(value: i32) -> u32 {
    u32::try_from(value).unwrap_or(0)
}

fn to_response(
    state: &AppState,
    row: GenerationRow,
    at: OffsetDateTime,
) -> Result<GenerationResponse, ApiError> {
    let status = GenerationStatus::parse(&row.status).ok_or_else(|| internal("status"))?;
    let params: GenerateParams =
        serde_json::from_value(row.params).map_err(|_| internal("params"))?;
    let relevance = match row.relevance {
        Some(value) => Some(serde_json::from_value(value).map_err(|_| internal("relevance"))?),
        None => None,
    };
    let succeeded = status == GenerationStatus::Succeeded;
    let drafts_expire_at = row
        .finished_at
        .filter(|_| succeeded)
        .map(generation::drafts_expire_at);
    // Expired drafts are hidden at once; housekeeping empties the column
    // within the hour (K8).
    let readable = drafts_expire_at.is_some_and(|expires| expires > at);
    let drafts: Vec<Draft> = match row.drafts.filter(|_| readable) {
        Some(value) => serde_json::from_value(value).map_err(|_| internal("drafts"))?,
        None => Vec::new(),
    };
    // A diagram reaches the browser only as a signed WebP URL, like an
    // uploaded question image (`docs/TRD.md` 7); this DTO is owner-only.
    let image_urls_expire_at = drafts
        .iter()
        .any(|draft| draft.image_key.is_some())
        .then(|| at + time::Duration::seconds(SIGNED_URL_TTL_SECS));
    let drafts = drafts
        .into_iter()
        .map(|draft| {
            let (image_url, image_thumb_url) =
                media::signed_pair(state, draft.image_key.as_deref(), at);
            GenerationDraft {
                body: draft.body,
                options: draft.options,
                image_key: draft.image_key,
                image_url,
                image_thumb_url,
            }
        })
        .collect();
    let error_code = match row.error_code.as_deref() {
        Some(code) => Some(GenerationErrorCode::parse(code).ok_or_else(|| internal("error_code"))?),
        None => None,
    };
    Ok(GenerationResponse {
        id: row.id,
        status,
        params,
        relevance,
        error_code,
        drafts,
        image_urls_expire_at,
        requested_count: count(row.requested_count),
        produced_count: count(row.produced_count),
        discarded_count: count(row.discarded_count),
        saved_count: count(row.saved_count),
        drafts_expire_at,
        created_at: row.created_at,
        finished_at: row.finished_at,
        poll_after_ms: status.is_running().then_some(POLL_AFTER_MS),
    })
}

/// Tokens a run adds, with the release price of the model the request was
/// registered with (K6: no price known = no cost estimate).
fn usage_delta(provider: &str, model: &str, added: Usage) -> UsageDelta<'static> {
    let price = ai::Provider::parse(provider).map(|provider| effective_price(provider, model));
    let prices = price.and_then(|price| {
        Some((
            price.input_per_mtok?,
            price.output_per_mtok?,
            price.currency.as_str(),
        ))
    });
    UsageDelta {
        input_tokens: added.input_tokens,
        output_tokens: added.output_tokens,
        price_input_per_mtok: prices.map(|(input, _, _)| input),
        price_output_per_mtok: prices.map(|(_, output, _)| output),
        cost_currency: prices.map(|(_, _, currency)| currency),
    }
}

/// `ai.generation_finished`: room, parameters, relevance, counts, tokens,
/// status.
async fn audit_finished(conn: &mut PgConnection, id: Uuid) -> Result<(), sqlx::Error> {
    let Some(row) = ai_generations::find(&mut *conn, id).await? else {
        return Ok(());
    };
    let verdict = row
        .relevance
        .as_ref()
        .and_then(|relevance| relevance.get("verdict"))
        .cloned();
    // Drafts that carry a diagram (S20); 0 once the drafts are emptied.
    let figure_count = row
        .drafts
        .as_ref()
        .and_then(|drafts| drafts.as_array())
        .map_or(0, |drafts| {
            drafts
                .iter()
                .filter(|draft| draft.get("image_key").is_some_and(|key| !key.is_null()))
                .count()
        });
    audit::insert(
        &mut *conn,
        &audit::AuditEntry {
            actor_id: Some(row.teacher_id),
            action: AUDIT_FINISHED,
            entity: AUDIT_ENTITY,
            entity_id: Some(row.id.to_string()),
            payload: json!({
                "room_id": row.room_id,
                "params": row.params,
                "provider": row.provider,
                "model": row.model,
                "prompt_version": row.prompt_version,
                "status": row.status,
                "error_code": row.error_code,
                "relevance": verdict,
                "requested_count": row.requested_count,
                "produced_count": row.produced_count,
                "discarded_count": row.discarded_count,
                "figure_count": figure_count,
                "input_tokens": row.input_tokens,
                "output_tokens": row.output_tokens,
            }),
        },
    )
    .await
}

/// Audit rows for requests the server ended in one statement (expiry,
/// restart, stale sweep). The rows are already final, so a failure here is
/// logged per request and never turns the caller's request into an error.
async fn audit_ended(pool: &PgPool, ended: &[EndedRow]) {
    if ended.is_empty() {
        return;
    }
    let mut conn = match pool.acquire().await {
        Ok(conn) => conn,
        Err(error) => {
            tracing::error!(%error, count = ended.len(), "audit ai.generation_finished tidak tertulis");
            return;
        }
    };
    for row in ended {
        if let Err(error) = audit_finished(&mut conn, row.id).await {
            tracing::error!(generation_id = %row.id, %error, "audit ai.generation_finished tidak tertulis");
        }
    }
}

/// Ends warnings nobody answered, so they stop blocking a new request
/// (decision S18: 10 minutes).
async fn expire_confirmations(
    pool: &PgPool,
    teacher_id: Option<Uuid>,
    at: OffsetDateTime,
) -> Result<u64, sqlx::Error> {
    let ended =
        ai_generations::expire_confirmations(pool, teacher_id, at - CONFIRMATION_TTL, at).await?;
    audit_ended(pool, &ended).await;
    Ok(ended.len() as u64)
}

/// Fails running rows no task of this process works on any more: a run that
/// panicked, a result that could not be saved, or a failed recovery at
/// startup. Without this such a row would hold the teacher's single slot
/// until the next restart.
pub async fn reap_stale(state: &AppState, at: OffsetDateTime) -> Result<u64, sqlx::Error> {
    let cutoff = at - state.ai.request_timeout() - STALE_MARGIN;
    let ended = ai_generations::fail_stale(&state.pool, &state.ai.tracked(), cutoff, at).await?;
    if !ended.is_empty() {
        tracing::warn!(
            count = ended.len(),
            "permintaan generate soal yang tersangkut ditutup"
        );
    }
    audit_ended(&state.pool, &ended).await;
    Ok(ended.len() as u64)
}

/// The teacher's running request, if any (`ai-status.active_generation_id`).
pub async fn active_generation(
    state: &AppState,
    teacher_id: Uuid,
) -> Result<Option<Uuid>, ApiError> {
    let at = now();
    expire_confirmations(&state.pool, Some(teacher_id), at).await?;
    reap_stale(state, at).await?;
    Ok(ai_usage::active_generation(&state.pool, teacher_id).await?)
}

/// Startup: rows a previous process left in `relevance_check` or
/// `generating` have no task any more (`docs/TRD.md` 6.14, restart).
pub async fn recover_interrupted(pool: &PgPool, at: OffsetDateTime) -> Result<u64, sqlx::Error> {
    let ended = ai_generations::fail_interrupted(pool, at).await?;
    audit_ended(pool, &ended).await;
    Ok(ended.len() as u64)
}

/// Hourly housekeeping: unanswered warnings and drafts older than 24 hours
/// (K8). Returns `(confirmations_expired, drafts_cleared)`.
pub async fn housekeep(pool: &PgPool, at: OffsetDateTime) -> Result<(u64, u64), sqlx::Error> {
    let expired = expire_confirmations(pool, None, at).await?;
    let cleared = ai_generations::clear_expired_drafts(pool, at - DRAFT_TTL).await?;
    Ok((expired, cleared))
}

/// Hourly housekeeping (S20, K16): the diagrams of requests that are over
/// and have no drafts left (saved, discarded, expired, failed, cancelled)
/// are deleted with their files, unless a question, an option, or another
/// request still uses the same picture. Returns how many were deleted.
///
/// Runs under the lock that storing a diagram takes, so a picture a running
/// request has just made is never deleted from under it. The files go
/// before the commit for the same reason.
pub async fn delete_unused_figures(
    pool: &PgPool,
    store: &impl ImageStore,
) -> Result<u64, sqlx::Error> {
    let mut tx = pool.begin().await?;
    ai_generation_images::lock(&mut *tx).await?;
    let released = ai_generation_images::release_finished(&mut *tx).await?;
    if released.is_empty() {
        return Ok(0);
    }
    let deleted = ai_generation_images::delete_unreferenced(&mut *tx, &released).await?;
    for image in &deleted {
        for key in [&image.key, &image.thumb_key] {
            // A file left behind is harmless: nothing refers to it any more.
            if let Err(error) = store.delete(key).await {
                tracing::warn!(%error, "berkas gambar draf AI tidak terhapus");
            }
        }
    }
    tx.commit().await?;
    Ok(deleted.len() as u64)
}

/// Where the diagrams of one request become question images (S20, ADR-26,
/// `docs/TRD.md` 6.16 stages 4 and 5).
struct StoredFigures<'a> {
    state: &'a AppState,
    generation_id: Uuid,
    teacher_id: Uuid,
}

impl StoredFigures<'_> {
    /// Rasterizes the checked SVG, compresses it like an upload, and records
    /// the picture for this request. The SVG itself is dropped here.
    /// `Ok(None)`: the diagram could not be drawn, which is the model's
    /// doing, not a server fault.
    async fn store(&self, svg: &str) -> Result<Option<String>, ApiError> {
        let out = match self
            .state
            .image_processor
            .process_figure(svg.to_owned())
            .await
        {
            Ok(out) => out,
            Err(error) => {
                // The error text is one of our own fixed messages; nothing of
                // the diagram is logged.
                tracing::info!(generation_id = %self.generation_id, %error, "diagram draf AI tidak bisa dirender");
                return Ok(None);
            }
        };
        let key = media::full_key(&out.sha256);
        let thumb = media::thumb_key(&key);
        let mut tx = self.state.pool.begin().await?;
        // Before the files are written, so the cleanup cannot delete them
        // between the write and the rows below.
        ai_generation_images::lock(&mut *tx).await?;
        self.state.images.put(&key, &out.full_webp).await?;
        self.state.images.put(&thumb, &out.thumb_webp).await?;
        images::insert(
            &mut *tx,
            &images::NewImage {
                key: &key,
                kind: KIND_QUESTION_IMAGE,
                thumb_key: &thumb,
                width: i32::try_from(out.width).unwrap_or(i32::MAX),
                height: i32::try_from(out.height).unwrap_or(i32::MAX),
                bytes: i32::try_from(out.full_webp.len()).unwrap_or(i32::MAX),
                uploaded_by: self.teacher_id,
            },
        )
        .await?;
        ai_generation_images::track(&mut *tx, self.generation_id, &key).await?;
        tx.commit().await?;
        Ok(Some(key))
    }
}

impl FigureRenderer for StoredFigures<'_> {
    fn render<'a>(
        &'a self,
        svg: &'a str,
    ) -> Pin<Box<dyn Future<Output = Option<String>> + Send + 'a>> {
        Box::pin(async move {
            match self.store(svg).await {
                Ok(key) => key,
                Err(error) => {
                    tracing::error!(generation_id = %self.generation_id, code = ?error.code, "gambar draf AI tidak tersimpan");
                    None
                }
            }
        })
    }
}

/// The row, only for the teacher who owns the room it belongs to.
async fn load_owned(
    state: &AppState,
    teacher_id: Uuid,
    room_id: Uuid,
    generation_id: Uuid,
) -> Result<GenerationRow, ApiError> {
    if rooms::find_for_teacher(&state.pool, teacher_id, room_id)
        .await?
        .is_none()
    {
        return Err(missing_or_forbidden(state, room_id).await);
    }
    ai_generations::find(&state.pool, generation_id)
        .await?
        .filter(|row| row.room_id == room_id && row.teacher_id == teacher_id)
        .ok_or_else(|| ApiError::with_message(ErrorCode::NotFound, NOT_FOUND_MESSAGE))
}

/// `POST /teacher/rooms/{id}/ai-generations`: register and start.
pub async fn create(
    state: &AppState,
    teacher_id: Uuid,
    room_id: Uuid,
    params: GenerateParams,
) -> Result<GenerationResponse, ApiError> {
    let Some(room) = rooms::find_for_teacher(&state.pool, teacher_id, room_id).await? else {
        return Err(missing_or_forbidden(state, room_id).await);
    };
    ensure_questions_editable(room.locked_at)?;
    let capacity = i64::try_from(state.room_limits.max_questions).unwrap_or(i64::MAX)
        - i64::from(room.question_count);
    // The limit is read again under the lock below; this first read only
    // lets a bad request fail before anything is locked.
    let (question_limit, figures_enabled) = ai_config::find(&state.pool)
        .await?
        .map_or((generation::QUESTION_LIMIT_DEFAULT, false), |config| {
            (config.max_questions_per_request, config.figures_enabled)
        });
    let params = generation::validate_params(params, capacity, question_limit, figures_enabled)?;
    // Requests that fail, are blocked, or are cancelled cost tokens without
    // using the daily quota; this keeps a loop of them slow.
    if state.ai.generate_limiter.check_key(&teacher_id).is_err() {
        return Err(ApiError::new(ErrorCode::RateLimited));
    }

    let at = now();
    let day = today(state, at);
    let offset = state.config.report_utc_offset;
    expire_confirmations(&state.pool, Some(teacher_id), at).await?;
    reap_stale(state, at).await?;

    let mut tx = state.pool.begin().await?;
    // Serialises registrations with configuration changes: the quota and the
    // monthly limit are read and the row inserted under one lock.
    ai_config::lock(&mut *tx).await?;
    let config = ai_config::find(&mut *tx).await?;
    if status_of(state, config.as_ref()) != FeatureStatus::Active {
        return Err(ApiError::new(ErrorCode::AiDisabled));
    }
    let Some(config) = config else {
        return Err(ApiError::new(ErrorCode::AiDisabled));
    };
    // Lowered or switched off by the super admin between the first read and
    // the lock.
    let params = generation::validate_params(
        params,
        capacity,
        config.max_questions_per_request,
        config.figures_enabled,
    )?;
    let month_tokens = ai_usage::tokens_between(&mut *tx, ai::month_start(day), day).await?;
    if ai::monthly_level(month_tokens, config.monthly_token_limit) == MonthlyLevel::Reached {
        return Err(ApiError::ai_limit_reached(
            ErrorCode::AiMonthlyLimitReached,
            generation::next_month_start(day, offset),
        ));
    }
    let used_today = ai_usage::quota_used(&mut *tx, teacher_id, day).await?;
    if ai::remaining_today(config.daily_limit, used_today) == 0 {
        return Err(ApiError::ai_limit_reached(
            ErrorCode::AiDailyLimitReached,
            generation::next_day_start(day, offset),
        ));
    }
    if let Some(running) = ai_usage::active_generation(&mut *tx, teacher_id).await? {
        return Err(ApiError::ai_generate_in_progress(Some(running)));
    }

    let id = Uuid::now_v7();
    let params_json = serde_json::to_value(&params).map_err(|_| internal("params"))?;
    let inserted = ai_generations::insert(
        &mut *tx,
        &NewGeneration {
            id,
            teacher_id,
            room_id,
            params: &params_json,
            provider: &config.provider,
            model: &config.model,
            prompt_version: PROMPT_VERSION,
            requested_count: i32::from(params.question_count),
            quota_day: day,
            now: at,
        },
    )
    .await;
    match inserted {
        Ok(()) => {}
        // The index is the last line of defence for two requests racing.
        Err(err) if ai_generations::is_running_conflict(&err) => {
            drop(tx);
            let running = ai_usage::active_generation(&state.pool, teacher_id).await?;
            return Err(ApiError::ai_generate_in_progress(running));
        }
        Err(err) => return Err(err.into()),
    }
    tx.commit().await?;

    spawn_run(state.clone(), id, Phase::Relevance);
    let row = ai_generations::find(&state.pool, id)
        .await?
        .ok_or_else(|| internal("row"))?;
    to_response(state, row, at)
}

/// `GET /teacher/rooms/{id}/ai-generations/{gid}`.
pub async fn get(
    state: &AppState,
    teacher_id: Uuid,
    room_id: Uuid,
    generation_id: Uuid,
) -> Result<GenerationResponse, ApiError> {
    let at = now();
    let mut row = load_owned(state, teacher_id, room_id, generation_id).await?;
    let ended = match GenerationStatus::parse(&row.status) {
        Some(GenerationStatus::AwaitingConfirmation) => {
            expire_confirmations(&state.pool, Some(teacher_id), at).await?
        }
        Some(GenerationStatus::RelevanceCheck | GenerationStatus::Generating) => {
            reap_stale(state, at).await?
        }
        _ => 0,
    };
    if ended > 0 {
        row = load_owned(state, teacher_id, room_id, generation_id).await?;
    }
    to_response(state, row, at)
}

/// `POST …/confirm`: "Tetap buat soal" after a partial verdict. Idempotent:
/// a request that already moved on is returned as it is.
pub async fn confirm(
    state: &AppState,
    teacher_id: Uuid,
    room_id: Uuid,
    generation_id: Uuid,
) -> Result<GenerationResponse, ApiError> {
    load_owned(state, teacher_id, room_id, generation_id).await?;
    expire_confirmations(&state.pool, Some(teacher_id), now()).await?;
    if ai_generations::confirm(&state.pool, generation_id).await? {
        spawn_run(state.clone(), generation_id, Phase::Generate);
    }
    get(state, teacher_id, room_id, generation_id).await
}

/// `POST …/cancel`: stops the request; quota is untouched (FR-92).
/// Idempotent: a finished request is returned as it is.
pub async fn cancel(
    state: &AppState,
    teacher_id: Uuid,
    room_id: Uuid,
    generation_id: Uuid,
) -> Result<GenerationResponse, ApiError> {
    load_owned(state, teacher_id, room_id, generation_id).await?;
    let mut tx = state.pool.begin().await?;
    let cancelled = ai_generations::finish(
        &mut *tx,
        generation_id,
        GenerationStatus::Cancelled.as_str(),
        None,
        None,
        // Tokens of the run are added by its own task when it stops.
        UsageDelta::default(),
        now(),
    )
    .await?;
    if cancelled {
        audit_finished(&mut tx, generation_id).await?;
    }
    tx.commit().await?;
    // After the row is final, so the task's own bookkeeping cannot win.
    state.ai.cancel(generation_id);
    get(state, teacher_id, room_id, generation_id).await
}

/// The request of this teacher and room whose drafts still wait for review
/// (`ai-status.reviewable_generation_id`, K8), so the editor can offer them
/// again after a reload.
pub async fn reviewable_generation(
    state: &AppState,
    teacher_id: Uuid,
    room_id: Uuid,
) -> Result<Option<Uuid>, ApiError> {
    Ok(ai_generations::reviewable(&state.pool, teacher_id, room_id, now() - DRAFT_TTL).await?)
}

/// `POST …/discard` (S19): the teacher drops drafts that were never saved,
/// which also frees the editor to start a new request. Idempotent: a
/// request without drafts is returned as it is. Quota stays used (FR-92:
/// the drafts were produced).
pub async fn discard(
    state: &AppState,
    teacher_id: Uuid,
    room_id: Uuid,
    generation_id: Uuid,
) -> Result<GenerationResponse, ApiError> {
    load_owned(state, teacher_id, room_id, generation_id).await?;
    let mut tx = state.pool.begin().await?;
    if ai_generations::discard_drafts(&mut *tx, generation_id).await? {
        super::admin::record(
            &mut *tx,
            teacher_id,
            "ai.drafts_discarded",
            AUDIT_ENTITY,
            generation_id,
            json!({ "room_id": room_id }),
        )
        .await?;
    }
    tx.commit().await?;
    get(state, teacher_id, room_id, generation_id).await
}

/// Starts the background run of one request. The task holds no database
/// connection while it waits for the provider.
fn spawn_run(state: AppState, id: Uuid, phase: Phase) {
    let (run_number, token) = state.ai.track(id);
    tokio::spawn(async move {
        let meter = Arc::new(UsageMeter::default());
        // The provider calls run in their own task, so a panic there is
        // caught here and the request still gets a final status.
        let mut work = tokio::spawn({
            let state = state.clone();
            let meter = meter.clone();
            async move {
                // The request budget covers relevance, every batch, and retries;
                // each provider call also has its own `AI_TIMEOUT_SECONDS`.
                tokio::time::timeout(state.ai.request_timeout(), run(&state, id, phase, &meter))
                    .await
            }
        });
        let outcome = tokio::select! {
            () = token.cancelled() => {
                work.abort();
                Outcome::Cancelled
            }
            joined = &mut work => match joined {
                Ok(Ok(Ok(outcome))) => outcome,
                Ok(Ok(Err(error))) => {
                    tracing::error!(generation_id = %id, code = ?error.code, "generate soal gagal di server");
                    Outcome::Failed(GenerationErrorCode::ProviderError)
                }
                Ok(Err(_elapsed)) => Outcome::Failed(GenerationErrorCode::Timeout),
                Err(join_error) => {
                    tracing::error!(generation_id = %id, panicked = join_error.is_panic(), "tugas generate soal berhenti tidak wajar");
                    Outcome::Failed(GenerationErrorCode::ProviderError)
                }
            },
        };
        state.ai.untrack(id, run_number);
        settle_with_retry(&state, id, &outcome, meter.take()).await;
    });
}

fn failure_code(failure: CallFailure) -> GenerationErrorCode {
    match failure {
        CallFailure::InvalidOutput => GenerationErrorCode::InvalidOutput,
        CallFailure::Truncated => GenerationErrorCode::OutputTruncated,
        CallFailure::Timeout => GenerationErrorCode::Timeout,
        // Key, balance, model, or a model that refuses every request shape:
        // retrying does not help, the super admin has to act (temuan
        // 2026-12-09).
        CallFailure::Provider(Some(_)) => GenerationErrorCode::ConfigError,
        CallFailure::Provider(None) => GenerationErrorCode::ProviderError,
    }
}

/// The provider calls of one run. Only the intermediate relevance result is
/// written here; every final status is written by [`settle`].
async fn run(
    state: &AppState,
    id: Uuid,
    phase: Phase,
    meter: &UsageMeter,
) -> Result<Outcome, ApiError> {
    let failed = Outcome::Failed(GenerationErrorCode::ProviderError);
    let Some(row) = ai_generations::find(&state.pool, id).await? else {
        return Ok(Outcome::Superseded);
    };
    // Cancelled or expired between the request and this task starting: do
    // not spend tokens on it.
    if row.status != phase.expected_status().as_str() {
        return Ok(Outcome::Superseded);
    }
    let params: GenerateParams =
        serde_json::from_value(row.params).map_err(|_| internal("params"))?;
    // The configuration as it is now: a key replaced meanwhile is used, a
    // feature switched off meanwhile lets the running request finish (6.14).
    let Some(config) = ai_config::find(&state.pool).await? else {
        tracing::warn!(generation_id = %id, "konfigurasi AI dihapus saat permintaan berjalan");
        return Ok(failed);
    };
    let provider_kind = parse_provider(&config)?;
    let Some(key) = stored_key(state, &config) else {
        tracing::error!(generation_id = %id, "API key AI tidak bisa dibaca dengan AI_SECRET_KEY server ini");
        return Ok(failed);
    };
    let Ok(provider) = state
        .ai
        .provider(provider_kind, config.base_url.as_deref(), key)
    else {
        tracing::error!(generation_id = %id, "klien HTTP provider AI tidak tersedia");
        return Ok(failed);
    };
    let Ok(_permit) = state.ai.generate_slots().acquire_owned().await else {
        tracing::error!(generation_id = %id, "semaphore generate soal tertutup");
        return Ok(failed);
    };
    let stored_mode = config.verified_mode.as_deref().and_then(OutputMode::parse);
    let memory = ModeMemory::new(stored_mode);
    let figures = StoredFigures {
        state,
        generation_id: id,
        teacher_id: row.teacher_id,
    };
    let settings = CallSettings {
        model: &config.model,
        call_timeout: state.ai.generate_timeout(),
        pace: state.ai.retry_pace(),
        mode: &memory,
        figures: &figures,
    };
    // A shape found by this request (the model changed what it accepts) is
    // stored for the next one. Conditional on the fingerprint, like
    // `mark_error`; a failure to store it changes nothing for this request.
    let fingerprint = config.verified_fingerprint.as_slice();
    let remember_mode = || async {
        let Some(mode) = memory.get().filter(|mode| Some(*mode) != stored_mode) else {
            return;
        };
        if let Err(error) =
            ai_config::set_verified_mode(&state.pool, fingerprint, mode.as_str()).await
        {
            tracing::error!(generation_id = %id, %error, "mode permintaan AI tidak tersimpan");
        }
    };
    // Key, balance, or model trouble makes the feature "Bermasalah" until the
    // super admin tests the connection again. A failure to record that must
    // not change how the request itself ends.
    let blame_config = |failure: CallFailure| async move {
        let CallFailure::Provider(Some(cause)) = failure else {
            return;
        };
        if let Err(error) =
            ai_config::mark_error(&state.pool, fingerprint, cause.as_str(), now()).await
        {
            tracing::error!(generation_id = %id, %error, "status Bermasalah tidak tercatat");
        }
    };

    if phase == Phase::Relevance {
        let result = check_relevance(&provider, &params, settings, meter).await;
        remember_mode().await;
        let output = match result {
            Ok(output) => output,
            Err(failure) => {
                blame_config(failure).await;
                return Ok(Outcome::Failed(failure_code(failure)));
            }
        };
        let relevance = Relevance::new(output, now());
        let next = match relevance.verdict {
            Verdict::Irrelevant => return Ok(Outcome::Blocked(relevance)),
            Verdict::Partial => GenerationStatus::AwaitingConfirmation,
            Verdict::Relevant => GenerationStatus::Generating,
        };
        let value = serde_json::to_value(&relevance).map_err(|_| internal("relevance"))?;
        // The tokens of the relevance call are written with the status, so a
        // restart or a failed final write cannot lose them (FR-92).
        let used = meter.take();
        let moved = ai_generations::set_relevance(
            &state.pool,
            id,
            &value,
            next.as_str(),
            usage_delta(&row.provider, &row.model, used),
        )
        .await;
        match moved {
            Ok(true) => {}
            Ok(false) => {
                meter.add(used);
                return Ok(Outcome::Superseded);
            }
            Err(error) => {
                meter.add(used);
                return Err(error.into());
            }
        }
        if next == GenerationStatus::AwaitingConfirmation {
            return Ok(Outcome::Parked);
        }
    }

    let result = generate_questions(&provider, &params, settings, meter).await;
    remember_mode().await;
    match result {
        // At least one draft passed; fewer than asked is still a success
        // (temuan 2026-12-09, 3.4): the counts tell the teacher.
        Ok(check) => Ok(Outcome::Succeeded(check)),
        Err(failure) => {
            blame_config(failure).await;
            Ok(Outcome::Failed(failure_code(failure)))
        }
    }
}

/// Saves the result of a run. A request must never stay in a running status
/// (it would hold the teacher's single slot), so a failed write is retried
/// and then replaced by a plain "failed" without the audit row.
async fn settle_with_retry(state: &AppState, id: Uuid, outcome: &Outcome, used: Usage) {
    for attempt in 1..=SETTLE_ATTEMPTS {
        match settle(state, id, outcome, used).await {
            Ok(()) => return,
            Err(error) => {
                tracing::error!(generation_id = %id, attempt, code = ?error.code, "hasil generate soal tidak tersimpan");
                tokio::time::sleep(Duration::from_secs(u64::from(attempt))).await;
            }
        }
    }
    let fallback = match ai_generations::find(&state.pool, id).await {
        Ok(Some(row)) => {
            ai_generations::finish(
                &state.pool,
                id,
                GenerationStatus::Failed.as_str(),
                Some(GenerationErrorCode::ProviderError.as_str()),
                None,
                usage_delta(&row.provider, &row.model, used),
                now(),
            )
            .await
        }
        Ok(None) => Ok(false),
        Err(error) => Err(error),
    };
    if let Err(error) = fallback {
        // The stale-run sweep ends the row once the run budget has passed.
        tracing::error!(generation_id = %id, %error, "permintaan generate soal tidak bisa ditutup");
    }
}

/// Writes the final status of a run together with its audit row. When
/// another transition already ended the request, only the tokens this run
/// used are added (FR-92: tokens always count in usage).
async fn settle(
    state: &AppState,
    id: Uuid,
    outcome: &Outcome,
    used: Usage,
) -> Result<(), ApiError> {
    let Some(row) = ai_generations::find(&state.pool, id).await? else {
        return Ok(());
    };
    let usage = usage_delta(&row.provider, &row.model, used);
    let at = now();
    let mut tx = state.pool.begin().await?;
    let finished = match outcome {
        Outcome::Succeeded(check) => {
            let drafts = serde_json::to_value(&check.drafts).map_err(|_| internal("drafts"))?;
            ai_generations::finish_succeeded(
                &mut *tx,
                id,
                &drafts,
                i32::try_from(check.drafts.len()).unwrap_or(i32::MAX),
                i32::try_from(check.discarded).unwrap_or(i32::MAX),
                usage,
                at,
            )
            .await?
        }
        Outcome::Blocked(relevance) => {
            let value = serde_json::to_value(relevance).map_err(|_| internal("relevance"))?;
            ai_generations::finish(
                &mut *tx,
                id,
                GenerationStatus::Blocked.as_str(),
                None,
                Some(&value),
                usage,
                at,
            )
            .await?
        }
        Outcome::Failed(code) => {
            ai_generations::finish(
                &mut *tx,
                id,
                GenerationStatus::Failed.as_str(),
                Some(code.as_str()),
                None,
                usage,
                at,
            )
            .await?
        }
        Outcome::Parked | Outcome::Superseded | Outcome::Cancelled => false,
    };
    if finished {
        audit_finished(&mut tx, id).await?;
    } else if used != Usage::default() {
        ai_generations::add_usage(&mut *tx, id, usage).await?;
    }
    tx.commit().await?;
    Ok(())
}
