//! Asisten AI flows (S16, ADR-20, `docs/TRD.md` 5, 6.14, 7): connection
//! test, save with the "tested with exactly these parameters" rule (FR-80),
//! enable/disable/delete, usage per teacher, and the teacher's status probe.
//!
//! The API key is decrypted only inside this module, held as [`ApiKey`], and
//! never placed in a response, an audit payload, or a log field.

use boemi_domain::{
    DomainError, ErrorCode, FieldError,
    ai::{
        self, ConfigState, ConnectionFailure, DAILY_LIMIT_DEFAULT, FeatureStatus, MODEL_MAX_CHARS,
        MonthlyLevel, Provider, UsagePeriod, curriculum, generation,
    },
};
use boemi_infra::repos::{
    ai_config::{self, AiConfigRow, AiConfigUpsert},
    ai_usage, rooms,
};
use serde_json::json;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use super::{
    admin::{now, record},
    rooms::missing_or_forbidden,
};
use crate::{
    ai::{
        VerifiedTest,
        net::validate_base_url,
        pricing::effective_price,
        provider::{AiProvider, OutputMode},
        secret::{ApiKey, KEY_VERSION, SecretBox, fingerprints_match},
    },
    error::ApiError,
    routes::{
        admin::ai::{
            AiConfigResponse, AiTestRequest, AiTestResponse, AiUsageCounts, AiUsageResponse,
            AiUsageRow, SaveAiConfigRequest,
        },
        teacher::ai::{AiStatusResponse, AiUnavailableReason},
    },
    state::AppState,
};

pub const API_KEY_REQUIRED_MESSAGE: &str = "API key wajib diisi.";
pub const API_KEY_INVALID_MESSAGE: &str = "API key tidak valid. Periksa lagi key-nya.";
/// Real provider keys are well under 300 bytes.
const API_KEY_MAX_BYTES: usize = 512;
pub const KEY_UNREADABLE_MESSAGE: &str =
    "API key tidak bisa dibaca di server ini. Isi ulang key, lalu uji koneksi.";
pub const CONSENT_REQUIRED_MESSAGE: &str = "Centang persetujuan ini untuk menyimpan.";
pub const BASE_URL_REQUIRED_MESSAGE: &str = "Alamat endpoint wajib diisi.";
pub const MODEL_REQUIRED_MESSAGE: &str = "Model wajib diisi.";
pub const MODEL_TOO_LONG_MESSAGE: &str = "Maksimal 200 karakter";
pub const MONTHLY_LIMIT_MESSAGE: &str = "Isi angka lebih dari 0, atau kosongkan.";
const AUDIT_ENTITY: &str = "ai_config";

fn require_secret(state: &AppState) -> Result<&SecretBox, ApiError> {
    state
        .ai
        .secret()
        .ok_or_else(|| ApiError::new(ErrorCode::AiSecretKeyMissing))
}

pub(crate) fn parse_provider(row: &AiConfigRow) -> Result<Provider, ApiError> {
    Provider::parse(&row.provider).ok_or_else(|| {
        tracing::error!(provider = %row.provider, "ai_config.provider tidak dikenal");
        ApiError::new(ErrorCode::InternalError)
    })
}

/// The stored key, when this server's `AI_SECRET_KEY` can read it.
pub(crate) fn stored_key(state: &AppState, row: &AiConfigRow) -> Option<ApiKey> {
    state
        .ai
        .secret()
        .and_then(|secret| secret.decrypt(&row.api_key_ciphertext).ok())
}

pub(crate) fn status_of(state: &AppState, row: Option<&AiConfigRow>) -> FeatureStatus {
    let config = row.map(|row| ConfigState {
        enabled: row.enabled,
        key_readable: stored_key(state, row).is_some(),
        verified_at: row.verified_at,
        last_error_at: row.last_error_at,
    });
    ai::feature_status(config.as_ref())
}

fn to_response(state: &AppState, row: Option<AiConfigRow>) -> Result<AiConfigResponse, ApiError> {
    let status = status_of(state, row.as_ref());
    let secret_key_configured = state.ai.secret().is_some();
    let Some(row) = row else {
        return Ok(AiConfigResponse {
            status,
            secret_key_configured,
            provider: None,
            base_url: None,
            model: None,
            api_key_hint: None,
            key_readable: false,
            effective_price_input_per_mtok: None,
            effective_price_output_per_mtok: None,
            price_currency: None,
            price_source: None,
            daily_limit: DAILY_LIMIT_DEFAULT,
            max_questions_per_request: generation::QUESTION_LIMIT_DEFAULT,
            monthly_token_limit: None,
            enabled: false,
            figures_enabled: false,
            verified_at: None,
            consented_at: None,
            consented_by_name: None,
            last_error_code: None,
            last_error_at: None,
            updated_at: None,
        });
    };
    let provider = parse_provider(&row)?;
    let price = effective_price(provider, &row.model);
    Ok(AiConfigResponse {
        status,
        secret_key_configured,
        provider: Some(provider),
        key_readable: stored_key(state, &row).is_some(),
        base_url: row.base_url,
        model: Some(row.model),
        api_key_hint: Some(row.api_key_hint),
        effective_price_input_per_mtok: price.input_per_mtok,
        effective_price_output_per_mtok: price.output_per_mtok,
        price_currency: Some(price.currency),
        price_source: Some(price.source),
        daily_limit: row.daily_limit,
        max_questions_per_request: row.max_questions_per_request,
        monthly_token_limit: row.monthly_token_limit,
        enabled: row.enabled,
        figures_enabled: row.figures_enabled,
        verified_at: Some(row.verified_at),
        consented_at: Some(row.consented_at),
        consented_by_name: row.consented_by_name,
        last_error_code: row.last_error_code,
        last_error_at: row.last_error_at,
        updated_at: Some(row.updated_at),
    })
}

pub async fn get(state: &AppState) -> Result<AiConfigResponse, ApiError> {
    to_response(state, ai_config::find(&state.pool).await?)
}

fn clean(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|v| !v.is_empty())
}

/// The endpoint only matters for Custom; for every other provider it is
/// ignored so a stale value in the form can never redirect a call.
fn endpoint_for(provider: Provider, raw: Option<&str>) -> Result<Option<String>, EndpointError> {
    if provider != Provider::Custom {
        return Ok(None);
    }
    let raw = clean(raw).ok_or(EndpointError::Missing)?;
    validate_base_url(raw)
        .map(Some)
        .map_err(|_| EndpointError::NotAllowed)
}

enum EndpointError {
    Missing,
    /// Not `https://`, malformed, or pointing at a local/private address (K7).
    NotAllowed,
}

fn model_error(model: &str) -> Option<FieldError> {
    if model.is_empty() {
        Some(FieldError::new("model", MODEL_REQUIRED_MESSAGE))
    } else if model.chars().count() > MODEL_MAX_CHARS {
        Some(FieldError::new("model", MODEL_TOO_LONG_MESSAGE))
    } else {
        None
    }
}

/// A key typed by the super admin: `None` when left empty, rejected when it
/// could not be a real key. The cap keeps a megabyte "key" from being
/// hashed, encrypted, stored, and sent as a header.
fn typed_key(raw: Option<&str>) -> Result<Option<ApiKey>, ApiError> {
    let Some(key) = raw.and_then(ApiKey::new) else {
        return Ok(None);
    };
    let value = key.expose();
    if value.len() > API_KEY_MAX_BYTES || value.chars().any(|c| c.is_control() || c == ' ') {
        return Err(ApiError::field("api_key", API_KEY_INVALID_MESSAGE));
    }
    Ok(Some(key))
}

/// `POST /admin/ai/test` (FR-79). Nothing is stored except the in-memory
/// record that this exact connection was verified.
pub async fn test_connection(
    state: &AppState,
    admin: Uuid,
    body: AiTestRequest,
) -> Result<AiTestResponse, ApiError> {
    if state.ai.test_limiter.check_key(&admin).is_err() {
        return Err(ApiError::new(ErrorCode::RateLimited));
    }
    let secret = require_secret(state)?;
    let provider = body.provider;
    let base_url = match endpoint_for(provider, body.base_url.as_deref()) {
        Ok(url) => url,
        Err(EndpointError::Missing) => {
            return Err(ApiError::field("base_url", BASE_URL_REQUIRED_MESSAGE));
        }
        Err(EndpointError::NotAllowed) => {
            return Err(ApiError::ai_connection_failed(
                ConnectionFailure::Unreachable,
            ));
        }
    };
    let model = clean(body.model.as_deref()).map(str::to_owned);
    if let Some(error) = model.as_deref().and_then(model_error) {
        return Err(DomainError::validation(vec![error]).into());
    }

    let row = ai_config::find(&state.pool).await?;
    let same_connection = |row: &AiConfigRow| {
        row.provider == provider.as_str() && row.base_url.as_deref() == base_url.as_deref()
    };
    let key = match typed_key(body.api_key.as_deref())? {
        Some(key) => key,
        None => row
            .as_ref()
            .filter(|row| same_connection(row))
            .and_then(|row| stored_key(state, row))
            .ok_or_else(|| ApiError::field("api_key", API_KEY_REQUIRED_MESSAGE))?,
    };

    let adapter = state
        .ai
        .provider(provider, base_url.as_deref(), key.clone())
        .map_err(ApiError::ai_connection_failed)?;
    let attempt = async {
        let models = adapter.list_models().await?;
        let mode = match &model {
            Some(model) => Some(adapter.probe(model).await?),
            None => None,
        };
        Ok::<_, ConnectionFailure>((models, mode))
    };
    let (models, probed_mode) = tokio::time::timeout(state.ai.test_timeout(), attempt)
        .await
        .unwrap_or(Err(ConnectionFailure::Timeout))
        .map_err(ApiError::ai_connection_failed)?;

    let tested_at = now();
    let test = VerifiedTest {
        connection_fingerprint: secret.fingerprint(provider, base_url.as_deref(), "", &key),
        // A Custom endpoint may answer `/models` without checking the key,
        // so its list proves nothing: there only a probed model counts.
        models: match provider {
            Provider::Custom => Vec::new(),
            Provider::Anthropic | Provider::Openai | Provider::Gemini => {
                models.clone().unwrap_or_default()
            }
        },
        probed_model: model.clone(),
        probed_mode,
        tested_at,
    };
    // A successful test of the stored connection refreshes `verified_at`,
    // which ends a "Bermasalah" status caused by an older error.
    if let Some(row) = row.as_ref().filter(|row| test.covers_model(&row.model)) {
        let stored = secret.fingerprint(provider, base_url.as_deref(), &row.model, &key);
        if fingerprints_match(&stored, &row.verified_fingerprint) {
            // The probe proved a shape only for the model it ran with.
            let mode = probed_mode
                .filter(|_| model.as_deref() == Some(row.model.as_str()))
                .map(OutputMode::as_str);
            ai_config::mark_verified(&state.pool, &stored, mode, tested_at).await?;
        }
    }
    state.ai.remember_test(admin, test).await;

    Ok(AiTestResponse {
        ok: true,
        model_list_available: models.is_some(),
        models,
        model_verified: model.is_some(),
        tested_at,
    })
}

fn host_of(base_url: Option<&str>) -> Option<String> {
    reqwest::Url::parse(base_url?)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
}

/// `PUT /admin/ai` (FR-76–FR-82).
pub async fn save(
    state: &AppState,
    admin: Uuid,
    body: SaveAiConfigRequest,
) -> Result<AiConfigResponse, ApiError> {
    let secret = require_secret(state)?;
    let provider = body.provider;
    let model = body.model.trim().to_owned();

    let mut errors: Vec<FieldError> = Vec::new();
    let base_url = match endpoint_for(provider, body.base_url.as_deref()) {
        Ok(url) => url,
        Err(EndpointError::Missing) => {
            errors.push(FieldError::new("base_url", BASE_URL_REQUIRED_MESSAGE));
            None
        }
        Err(EndpointError::NotAllowed) => {
            errors.push(FieldError::new(
                "base_url",
                ConnectionFailure::Unreachable.message(),
            ));
            None
        }
    };
    errors.extend(model_error(&model));
    let daily_limit = match ai::validate_daily_limit(body.daily_limit) {
        Ok(limit) => limit,
        Err(error) => {
            errors.push(error);
            DAILY_LIMIT_DEFAULT
        }
    };
    let submitted_question_limit = match body.max_questions_per_request {
        Some(value) => match generation::validate_question_limit(value) {
            Ok(limit) => Some(limit),
            Err(error) => {
                errors.push(error);
                None
            }
        },
        None => None,
    };
    if body.monthly_token_limit.is_some_and(|limit| limit <= 0) {
        errors.push(FieldError::new(
            "monthly_token_limit",
            MONTHLY_LIMIT_MESSAGE,
        ));
    }
    if !errors.is_empty() {
        return Err(DomainError::validation(errors).into());
    }

    let mut tx = state.pool.begin().await?;
    ai_config::lock(&mut *tx).await?;
    let row = ai_config::find(&mut *tx).await?;
    // Not sent = keep what is stored (older clients never send it).
    let question_limit = submitted_question_limit
        .or_else(|| row.as_ref().map(|r| r.max_questions_per_request))
        .unwrap_or(generation::QUESTION_LIMIT_DEFAULT);
    // K10: off until the super admin turns it on; not sent = unchanged.
    let figures_enabled = body
        .figures_enabled
        .or_else(|| row.as_ref().map(|r| r.figures_enabled))
        .unwrap_or(false);
    let provider_changed = row
        .as_ref()
        .is_none_or(|row| row.provider != provider.as_str());

    let new_key = typed_key(body.api_key.as_deref())?;
    // The stored key is reused only for the connection it was saved for:
    // same provider and same endpoint, exactly as in `test_connection`. A
    // changed Custom endpoint is another recipient and needs the key typed.
    let key_row = row
        .as_ref()
        .filter(|row| !provider_changed && row.base_url.as_deref() == base_url.as_deref());
    let key = match (&new_key, key_row) {
        (Some(key), _) => key.clone(),
        (None, Some(row)) => stored_key(state, row)
            .ok_or_else(|| ApiError::field("api_key", KEY_UNREADABLE_MESSAGE))?,
        (None, None) => return Err(ApiError::field("api_key", API_KEY_REQUIRED_MESSAGE)),
    };
    if provider_changed && body.consent != Some(true) {
        return Err(ApiError::field("consent", CONSENT_REQUIRED_MESSAGE));
    }

    // FR-80: the saved provider, endpoint, model, and key must be exactly
    // what a successful test covered: either the stored connection, or a
    // test this super admin ran within the last ten minutes.
    let fingerprint = secret.fingerprint(provider, base_url.as_deref(), &model, &key);
    let unchanged = row
        .as_ref()
        .is_some_and(|row| fingerprints_match(&row.verified_fingerprint, &fingerprint));
    let tested = state.ai.recall_test(admin).await.filter(|test| {
        let connection = secret.fingerprint(provider, base_url.as_deref(), "", &key);
        fingerprints_match(&test.connection_fingerprint, &connection) && test.covers_model(&model)
    });
    if !unchanged && tested.is_none() {
        return Err(ApiError::new(ErrorCode::AiNotVerified));
    }

    let timestamp = now();
    let (ciphertext, hint) = match (&new_key, key_row) {
        (None, Some(row)) => (row.api_key_ciphertext.clone(), row.api_key_hint.clone()),
        _ => (
            secret.encrypt(&key).map_err(|e| {
                tracing::error!(error = %e, "enkripsi API key AI gagal");
                ApiError::new(ErrorCode::InternalError)
            })?,
            ai::api_key_hint(key.expose()),
        ),
    };
    let kept = row.as_ref().filter(|_| !provider_changed);
    let enabled = kept.is_none_or(|row| row.enabled);
    let (consented_at, consented_by) = kept.map_or((timestamp, admin), |row| {
        (row.consented_at, row.consented_by)
    });
    // A newly verified connection starts clean; an unchanged one keeps its
    // verification time and any error recorded after it.
    // A cached test only counts for a connection that actually changed.
    // Saving limits on an unchanged connection must not move
    // `verified_at` backwards or hide a provider error recorded since.
    let fresh_test = tested.as_ref().filter(|_| !unchanged);
    // A changed connection needs a request shape the model accepts, proven
    // now: a model picked from the list was not probed by the test, and a
    // model can be listed yet refuse every shape (temuan 2026-12-09). Runs
    // inside the lock; the probe is one tiny call bounded like a test.
    let verified_mode = match fresh_test {
        Some(test) => match test
            .probed_mode
            .filter(|_| test.probed_model.as_deref() == Some(&*model))
        {
            Some(mode) => Some(mode),
            None => {
                let adapter = state
                    .ai
                    .provider(provider, base_url.as_deref(), key.clone())
                    .map_err(ApiError::ai_connection_failed)?;
                let mode = tokio::time::timeout(state.ai.test_timeout(), adapter.probe(&model))
                    .await
                    .unwrap_or(Err(ConnectionFailure::Timeout))
                    .map_err(ApiError::ai_connection_failed)?;
                Some(mode)
            }
        },
        None => kept
            .and_then(|row| row.verified_mode.as_deref())
            .and_then(OutputMode::parse),
    };
    let (verified_at, last_error_code, last_error_at) = match (fresh_test, kept) {
        (Some(test), _) => (test.tested_at, None, None),
        (None, Some(row)) => (
            row.verified_at,
            row.last_error_code.clone(),
            row.last_error_at,
        ),
        // Unreachable: without a row the save is never `unchanged`, so a
        // test was required above.
        (None, None) => (timestamp, None, None),
    };

    ai_config::upsert(
        &mut *tx,
        &AiConfigUpsert {
            provider: provider.as_str(),
            base_url: base_url.as_deref(),
            model: &model,
            api_key_ciphertext: &ciphertext,
            api_key_hint: &hint,
            key_version: KEY_VERSION,
            daily_limit,
            max_questions_per_request: question_limit,
            monthly_token_limit: body.monthly_token_limit,
            enabled,
            consented_at,
            consented_by,
            verified_fingerprint: &fingerprint,
            verified_at,
            last_error_code: last_error_code.as_deref(),
            last_error_at,
            verified_mode: verified_mode.map(OutputMode::as_str),
        },
        admin,
        timestamp,
    )
    .await?;
    ai_config::set_figures_enabled(&mut *tx, figures_enabled).await?;

    // Audit (FR-87): which fields changed and their non-secret values. The
    // key appears only as its masked hint, the endpoint only as its host.
    let mut changed: Vec<&str> = Vec::new();
    match &row {
        None => {
            changed.extend([
                "provider",
                "model",
                "daily_limit",
                "max_questions_per_request",
            ]);
            if figures_enabled {
                changed.push("figures_enabled");
            }
        }
        Some(old) => {
            if provider_changed {
                changed.push("provider");
            }
            if old.base_url.as_deref() != base_url.as_deref() {
                changed.push("base_url");
            }
            if old.model != model {
                changed.push("model");
            }
            if old.daily_limit != daily_limit {
                changed.push("daily_limit");
            }
            if old.max_questions_per_request != question_limit {
                changed.push("max_questions_per_request");
            }
            if old.monthly_token_limit != body.monthly_token_limit {
                changed.push("monthly_token_limit");
            }
            if old.figures_enabled != figures_enabled {
                changed.push("figures_enabled");
            }
        }
    }
    record(
        &mut *tx,
        admin,
        "ai.config_changed",
        AUDIT_ENTITY,
        Uuid::nil(),
        json!({
            "changed": changed,
            "provider": provider.as_str(),
            "model": model,
            "base_url_host": host_of(base_url.as_deref()),
            "daily_limit": daily_limit,
            "daily_limit_before": row.as_ref().map(|r| r.daily_limit),
            "max_questions_per_request": question_limit,
            "max_questions_per_request_before":
                row.as_ref().map(|r| r.max_questions_per_request),
            "monthly_token_limit": body.monthly_token_limit,
            "figures_enabled": figures_enabled,
        }),
    )
    .await?;
    if new_key.is_some() && row.is_some() {
        record(
            &mut *tx,
            admin,
            "ai.key_replaced",
            AUDIT_ENTITY,
            Uuid::nil(),
            json!({ "api_key_hint": hint }),
        )
        .await?;
    }
    if provider_changed {
        record(
            &mut *tx,
            admin,
            "ai.consented",
            AUDIT_ENTITY,
            Uuid::nil(),
            json!({ "provider": provider.as_str() }),
        )
        .await?;
        record(
            &mut *tx,
            admin,
            "ai.enabled",
            AUDIT_ENTITY,
            Uuid::nil(),
            json!({ "cause": "saved" }),
        )
        .await?;
    }
    // Consumed while the lock is still held, so a concurrent save cannot
    // reuse the same test for another model.
    if tested.is_some() {
        state.ai.forget_test(admin).await;
    }
    tx.commit().await?;
    get(state).await
}

/// `POST /admin/ai/enable` / `disable` (FR-83). Idempotent; audited only
/// when the switch actually moves.
pub async fn set_enabled(
    state: &AppState,
    admin: Uuid,
    enabled: bool,
) -> Result<AiConfigResponse, ApiError> {
    let mut tx = state.pool.begin().await?;
    ai_config::lock(&mut *tx).await?;
    let Some(row) = ai_config::find(&mut *tx).await? else {
        return Err(ApiError::new(ErrorCode::AiNotVerified));
    };
    if row.enabled != enabled {
        ai_config::set_enabled(&mut *tx, enabled, admin, now()).await?;
        let action = if enabled { "ai.enabled" } else { "ai.disabled" };
        record(
            &mut *tx,
            admin,
            action,
            AUDIT_ENTITY,
            Uuid::nil(),
            json!({}),
        )
        .await?;
    }
    tx.commit().await?;
    get(state).await
}

/// `DELETE /admin/ai`: removes the row; usage history stays (FR-87).
pub async fn delete(state: &AppState, admin: Uuid) -> Result<AiConfigResponse, ApiError> {
    let mut tx = state.pool.begin().await?;
    ai_config::lock(&mut *tx).await?;
    if let Some(row) = ai_config::find(&mut *tx).await? {
        ai_config::delete(&mut *tx).await?;
        record(
            &mut *tx,
            admin,
            "ai.config_deleted",
            AUDIT_ENTITY,
            Uuid::nil(),
            json!({ "provider": row.provider }),
        )
        .await?;
    }
    tx.commit().await?;
    state.ai.forget_test(admin).await;
    get(state).await
}

pub(crate) fn today(state: &AppState, at: OffsetDateTime) -> Date {
    ai::local_date(at, state.config.report_utc_offset)
}

fn format_date(date: Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

fn add_cost(total: &mut Option<f64>, cost: Option<f64>) {
    if let Some(cost) = cost {
        *total = Some(total.unwrap_or(0.0) + cost);
    }
}

/// `GET /admin/ai/usage` (FR-84, FR-85, K9).
pub async fn usage(state: &AppState, period: UsagePeriod) -> Result<AiUsageResponse, ApiError> {
    let today = today(state, now());
    let (from, to) = period.range(today);
    let rows = ai_usage::by_teacher(&state.pool, from, to).await?;
    let mut totals = AiUsageCounts::default();
    let mut items: Vec<AiUsageRow> = rows
        .into_iter()
        .map(|row| {
            totals.succeeded += row.succeeded;
            totals.failed += row.failed;
            totals.blocked += row.blocked;
            totals.questions += row.questions;
            totals.input_tokens += row.input_tokens;
            totals.output_tokens += row.output_tokens;
            add_cost(&mut totals.cost_usd, row.cost_usd);
            add_cost(&mut totals.cost_idr, row.cost_idr);
            AiUsageRow {
                teacher_id: row.teacher_id,
                full_name: row.full_name,
                counts: AiUsageCounts {
                    succeeded: row.succeeded,
                    failed: row.failed,
                    blocked: row.blocked,
                    questions: row.questions,
                    input_tokens: row.input_tokens,
                    output_tokens: row.output_tokens,
                    cost_usd: row.cost_usd,
                    cost_idr: row.cost_idr,
                },
            }
        })
        .collect();
    // Highest estimated cost first (USD, then Rupiah), then most tokens,
    // then name so the order is stable.
    items.sort_by(|a, b| {
        let cost = |c: &AiUsageCounts| (c.cost_usd.unwrap_or(-1.0), c.cost_idr.unwrap_or(-1.0));
        let (a_usd, a_idr) = cost(&a.counts);
        let (b_usd, b_idr) = cost(&b.counts);
        b_usd
            .total_cmp(&a_usd)
            .then(b_idr.total_cmp(&a_idr))
            .then(
                (b.counts.input_tokens + b.counts.output_tokens)
                    .cmp(&(a.counts.input_tokens + a.counts.output_tokens)),
            )
            .then_with(|| a.full_name.cmp(&b.full_name))
    });

    let month_tokens_used =
        ai_usage::tokens_between(&state.pool, ai::month_start(today), today).await?;
    let monthly_token_limit = ai_config::find(&state.pool)
        .await?
        .and_then(|row| row.monthly_token_limit);
    Ok(AiUsageResponse {
        period,
        from: format_date(from),
        to: format_date(to),
        teachers: i64::try_from(items.len()).unwrap_or(i64::MAX),
        totals,
        items,
        month_tokens_used,
        monthly_token_limit,
        monthly_percent: ai::monthly_percent(month_tokens_used, monthly_token_limit),
        monthly_level: ai::monthly_level(month_tokens_used, monthly_token_limit),
    })
}

/// `GET /teacher/rooms/{id}/ai-status` (FR-88, FR-90). Ownership as for every
/// teacher endpoint: another teacher's room → 403, missing → 404.
pub async fn room_status(
    state: &AppState,
    teacher_id: Uuid,
    room_id: Uuid,
) -> Result<AiStatusResponse, ApiError> {
    let Some(room) = rooms::find_for_teacher(&state.pool, teacher_id, room_id).await? else {
        return Err(missing_or_forbidden(state, room_id).await);
    };
    let row = ai_config::find(&state.pool).await?;
    let status = status_of(state, row.as_ref());
    let daily_limit = row.as_ref().map_or(DAILY_LIMIT_DEFAULT, |r| r.daily_limit);
    let today = today(state, now());
    let used_today = ai_usage::quota_used(&state.pool, teacher_id, today).await?;
    let month_tokens = ai_usage::tokens_between(&state.pool, ai::month_start(today), today).await?;
    let monthly_limit = row.as_ref().and_then(|r| r.monthly_token_limit);
    let within_month = ai::monthly_level(month_tokens, monthly_limit) != MonthlyLevel::Reached;
    let capacity = i64::try_from(state.room_limits.max_questions).unwrap_or(i64::MAX)
        - i64::from(room.question_count);
    let unavailable_reason = match status {
        FeatureStatus::NotConfigured | FeatureStatus::Inactive => {
            Some(AiUnavailableReason::Disabled)
        }
        FeatureStatus::Problem => Some(AiUnavailableReason::Problem),
        FeatureStatus::Active if !within_month => Some(AiUnavailableReason::MonthlyLimit),
        FeatureStatus::Active => None,
    };
    let class_names: Vec<String> = rooms::target_classes(&state.pool, &[room_id])
        .await?
        .into_iter()
        .map(|class| class.name)
        .collect();
    Ok(AiStatusResponse {
        available: unavailable_reason.is_none(),
        unavailable_reason,
        remaining_today: ai::remaining_today(daily_limit, used_today),
        daily_limit,
        max_questions_per_request: row
            .as_ref()
            .map_or(generation::QUESTION_LIMIT_DEFAULT, |r| {
                r.max_questions_per_request
            }),
        figures_available: row.as_ref().is_some_and(|r| r.figures_enabled),
        quota_resets_at: generation::next_day_start(today, state.config.report_utc_offset),
        room_capacity_left: capacity.max(0),
        active_generation_id: super::ai_generation::active_generation(state, teacher_id).await?,
        reviewable_generation_id: super::ai_generation::reviewable_generation(
            state, teacher_id, room_id,
        )
        .await?,
        subjects: curriculum::subject_names(),
        suggested_grade: curriculum::suggested_grade(&class_names),
        suggested_subject: curriculum::suggested_subject(&room.subject_name).map(str::to_owned),
    })
}
