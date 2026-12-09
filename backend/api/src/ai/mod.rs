//! Asisten AI (S16, ADR-20): everything that talks to the provider or
//! touches its API key. Only the backend ever calls a provider
//! (`docs/TRD.md` 7); business rules live in `boemi_domain::ai` and the
//! flows in `services::ai` (configuration) and `services::ai_generation`
//! (generate soal, S18).

pub mod generate;
pub mod net;
pub mod pricing;
pub mod prompt;
pub mod provider;
pub mod secret;

use std::{
    collections::HashMap,
    num::NonZeroU32,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;

use boemi_domain::ai::{ConnectionFailure, Provider};
use boemi_infra::Config;
use governor::{Quota, RateLimiter};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::state::KeyedLimiter;
use provider::{AnyProvider, Routing};
use secret::{ApiKey, SecretBox};

/// Budget of one connection test, below the 30 s request timeout of the API.
pub const TEST_TIMEOUT: Duration = Duration::from_secs(15);
/// Fake-server tests fail fast instead of waiting 15 seconds.
const TEST_TIMEOUT_WITH_OVERRIDE: Duration = Duration::from_secs(2);
/// `POST /admin/ai/test`: every test calls a paid API (`docs/TRD.md` 5).
pub const TESTS_PER_MINUTE: u32 = 10;
/// `POST /teacher/rooms/{id}/ai-generations` per teacher (S18).
pub const GENERATIONS_PER_MINUTE: u32 = 10;
/// How long a successful test may be used to save a configuration (FR-80).
pub const VERIFIED_TTL: Duration = Duration::from_secs(10 * 60);
/// A request may take this many call budgets in a row.
const REQUEST_TIMEOUT_CALLS: u32 = 5;
/// Ceiling of one request's budget, whatever `AI_TIMEOUT_SECONDS` says.
const REQUEST_TIMEOUT_MAX: Duration = Duration::from_secs(15 * 60);

/// The last successful connection test of one super admin, kept in memory
/// until the configuration is saved (before the first save there is no
/// `ai_config` row to hold it).
#[derive(Debug, Clone)]
pub struct VerifiedTest {
    /// Fingerprint of provider + endpoint + key with an empty model.
    pub connection_fingerprint: [u8; 32],
    /// Models the provider listed; saving any of them needs no second test.
    pub models: Vec<String>,
    /// Model proven by a probe request (typed manually, FR-79).
    pub probed_model: Option<String>,
    /// Request shape the probe of `probed_model` was answered in.
    pub probed_mode: Option<provider::OutputMode>,
    pub tested_at: OffsetDateTime,
}

impl VerifiedTest {
    pub fn covers_model(&self, model: &str) -> bool {
        self.probed_model.as_deref() == Some(model) || self.models.iter().any(|m| m == model)
    }
}

/// Shared AI state: the secret box, the guarded HTTP client, the test rate
/// limit, and the verified-test cache.
pub struct AiRuntime {
    secret: Option<SecretBox>,
    client: Option<reqwest::Client>,
    routing: Routing,
    test_timeout: Duration,
    pub test_limiter: Arc<KeyedLimiter>,
    verified: moka::future::Cache<Uuid, VerifiedTest>,
    /// `AI_MAX_CONCURRENT`: provider calls of generate requests at once.
    /// Separate from the heavy-job slot: these wait for the network, not CPU.
    generate_slots: Arc<Semaphore>,
    /// `AI_TIMEOUT_SECONDS`: budget of one provider call.
    generate_timeout: Duration,
    retry_pace: generate::RetryPace,
    /// Cancel handles of the generate tasks running in this process, each
    /// with the number of the run that owns it.
    running: Mutex<HashMap<Uuid, (u64, CancellationToken)>>,
    next_run: AtomicU64,
    /// `POST …/ai-generations`: registrations per teacher per minute. Failed,
    /// blocked, and cancelled requests cost the school tokens without using
    /// the daily quota, so they are at least slowed down.
    pub generate_limiter: Arc<KeyedLimiter>,
}

impl AiRuntime {
    pub fn new(config: &Config) -> Self {
        let (routing, test_timeout) = match (&config.ai_base_url_override, config.ai_fake_provider)
        {
            (Some(url), _) => (Routing::Override(url.clone()), TEST_TIMEOUT_WITH_OVERRIDE),
            (None, true) => (Routing::Fake, TEST_TIMEOUT),
            (None, false) => (Routing::Real, TEST_TIMEOUT),
        };
        let client = match routing {
            Routing::Override(_) => net::unguarded_test_client(test_timeout),
            Routing::Real | Routing::Fake => net::guarded_client(&config.app_version, test_timeout),
        }
        .map_err(|e| tracing::warn!(error = %e, "klien HTTP provider AI gagal dibuat"))
        .ok();
        let routing_is_override = matches!(routing, Routing::Override(_));
        if matches!(routing, Routing::Fake) {
            tracing::warn!("AI_FAKE_PROVIDER aktif: provider AI tiruan, hanya untuk development");
        }
        Self {
            secret: SecretBox::from_config(config.ai_secret_key.as_deref()),
            client,
            routing,
            test_timeout,
            test_limiter: Arc::new(RateLimiter::keyed(Quota::per_minute(
                NonZeroU32::new(TESTS_PER_MINUTE).unwrap_or(NonZeroU32::MIN),
            ))),
            verified: moka::future::Cache::builder()
                .max_capacity(64)
                .time_to_live(VERIFIED_TTL)
                .build(),
            generate_slots: Arc::new(Semaphore::new(
                config.ai_max_concurrent.clamp(1, Semaphore::MAX_PERMITS),
            )),
            generate_timeout: Duration::from_secs(config.ai_timeout_seconds),
            retry_pace: match routing_is_override {
                true => generate::RetryPace::Fast,
                false => generate::RetryPace::Standard,
            },
            running: Mutex::new(HashMap::new()),
            next_run: AtomicU64::new(0),
            generate_limiter: Arc::new(RateLimiter::keyed(Quota::per_minute(
                NonZeroU32::new(GENERATIONS_PER_MINUTE).unwrap_or(NonZeroU32::MIN),
            ))),
        }
    }

    pub fn generate_slots(&self) -> Arc<Semaphore> {
        self.generate_slots.clone()
    }

    /// Budget of one provider call (`AI_TIMEOUT_SECONDS`).
    pub fn generate_timeout(&self) -> Duration {
        self.generate_timeout
    }

    /// Budget of one background run of a request: relevance, every batch,
    /// cut-off retries, and the top-up round. Separate from the call budget
    /// (temuan 2026-12-09, C): a few calls in a row, never more than
    /// [`REQUEST_TIMEOUT_MAX`].
    pub fn request_timeout(&self) -> Duration {
        self.generate_timeout
            .saturating_mul(REQUEST_TIMEOUT_CALLS)
            .min(REQUEST_TIMEOUT_MAX)
            .max(self.generate_timeout)
    }

    pub fn retry_pace(&self) -> generate::RetryPace {
        self.retry_pace
    }

    /// Registers a generate task so `cancel` can stop its provider call.
    /// Returns the number of this run together with its token: a request
    /// has two runs when the teacher confirms a warning.
    pub fn track(&self, generation_id: Uuid) -> (u64, CancellationToken) {
        let run = self.next_run.fetch_add(1, Ordering::Relaxed);
        let token = CancellationToken::new();
        self.running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(generation_id, (run, token.clone()));
        (run, token)
    }

    /// Forgets a finished run. A newer run of the same request (started by
    /// `confirm` while the first one was still wrapping up) keeps its handle.
    pub fn untrack(&self, generation_id: Uuid, run: u64) {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        if running
            .get(&generation_id)
            .is_some_and(|(current, _)| *current == run)
        {
            running.remove(&generation_id);
        }
    }

    /// Stops the task of this request, if it runs in this process.
    pub fn cancel(&self, generation_id: Uuid) {
        if let Some((_, token)) = self
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&generation_id)
        {
            token.cancel();
        }
    }

    /// Requests a task of this process is working on right now.
    pub fn tracked(&self) -> Vec<Uuid> {
        self.running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .keys()
            .copied()
            .collect()
    }

    /// `None` when `AI_SECRET_KEY` is empty (`AI_SECRET_KEY_MISSING`).
    pub fn secret(&self) -> Option<&SecretBox> {
        self.secret.as_ref()
    }

    pub fn test_timeout(&self) -> Duration {
        self.test_timeout
    }

    /// The adapter for one configuration. Without a working HTTP client the
    /// provider is simply unreachable.
    pub fn provider(
        &self,
        provider: Provider,
        base_url: Option<&str>,
        key: ApiKey,
    ) -> Result<AnyProvider, ConnectionFailure> {
        let client = self.client.clone().ok_or(ConnectionFailure::Unreachable)?;
        Ok(AnyProvider::new(
            client,
            &self.routing,
            provider,
            base_url,
            key,
        ))
    }

    pub async fn remember_test(&self, admin: Uuid, test: VerifiedTest) {
        self.verified.insert(admin, test).await;
    }

    pub async fn recall_test(&self, admin: Uuid) -> Option<VerifiedTest> {
        self.verified.get(&admin).await
    }

    pub async fn forget_test(&self, admin: Uuid) {
        self.verified.invalidate(&admin).await;
    }
}
