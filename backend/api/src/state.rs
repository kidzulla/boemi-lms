use std::{sync::Arc, time::Duration};

use std::num::NonZeroU32;

use boemi_domain::{auth::LockoutPolicy, rooms::RoomLimits};
use boemi_infra::{
    Config, ImageProcessor, ImageUrlSigner, LocalImageStore, PasswordHashError, PasswordHasher,
    SessionCache,
};
use governor::{
    Quota, RateLimiter,
    clock::{DefaultClock, QuantaInstant},
    middleware::NoOpMiddleware,
    state::keyed::DashMapStateStore,
};
use sqlx::PgPool;
use thiserror::Error;
use tower_governor::{
    governor::{GovernorConfig, GovernorConfigBuilder},
    key_extractor::SmartIpKeyExtractor,
};
use uuid::Uuid;

/// Optional rate limiter for `POST /auth/login` per client IP
/// (`LOGIN_RATE_LIMIT_PER_MINUTE`, off by default since S9; `docs/TRD.md` 5).
/// Caddy sets `X-Forwarded-For`; locally the peer address from `ConnectInfo`
/// is used.
pub type LoginLimiter = GovernorConfig<SmartIpKeyExtractor, NoOpMiddleware<QuantaInstant>>;

/// In-memory limiter keyed by an id (student or attempt), checked inside the
/// handler once the session is known (`docs/TRD.md` 5: Room ID 20/menit per
/// siswa, autosave 5/detik per attempt).
pub type KeyedLimiter = RateLimiter<Uuid, DashMapStateStore<Uuid>, DefaultClock>;

#[derive(Debug, Error)]
pub enum StateError {
    #[error(transparent)]
    PasswordHasher(#[from] PasswordHashError),
    #[error("konfigurasi rate limit login tidak valid")]
    LoginLimiter,
}

/// Shared, cheaply cloneable application state.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Arc<Config>,
    pub hasher: PasswordHasher,
    pub sessions: SessionCache,
    pub lockout: LockoutPolicy,
    /// `None` when `LOGIN_RATE_LIMIT_PER_MINUTE=0` (the default).
    pub login_limiter: Option<Arc<LoginLimiter>>,
    /// Local disk only in the MVP (CLAUDE.md); `IMAGE_STORAGE_DIR`.
    pub images: LocalImageStore,
    /// Compression pipeline (`docs/TRD.md` 6.9), one image at a time.
    pub image_processor: ImageProcessor,
    /// Signs short-lived question image URLs (`docs/TRD.md` 7).
    pub image_signer: ImageUrlSigner,
    /// ADR-07 limits from `ROOM_MAX_QUESTIONS` / `ROOM_MAX_OPTIONS`.
    pub room_limits: RoomLimits,
    /// `GET /student/rooms/{code}` + `POST …/attempt`: 20 per minute per student.
    pub room_lookup_limiter: Arc<KeyedLimiter>,
    /// `GET /monitor/rooms/{code}`: 20 per minute per user (S11).
    pub monitor_lookup_limiter: Arc<KeyedLimiter>,
    /// Dedup of the `room.monitor_opened` audit: one row per (user, room)
    /// per 30 minutes (`docs/TRD.md` 5).
    pub monitor_audit_dedup: moka::future::Cache<(Uuid, Uuid), ()>,
    /// Live events per monitored room (S13, ADR-16, `docs/TRD.md` 6.11).
    pub monitor_hub: crate::monitor_hub::RoomEventHub,
    /// Open `GET /monitor/events` streams, at most `MONITOR_MAX_STREAMS`;
    /// full → `429` and the dashboard polls instead (S13).
    pub monitor_streams: Arc<tokio::sync::Semaphore>,
    /// `: ping` + session check interval of the stream (20 s; tests shorten it).
    pub monitor_heartbeat: Duration,
    /// `PUT /student/attempts/{id}/answers/{qid}`: 5 per second per attempt.
    pub autosave_limiter: Arc<KeyedLimiter>,
    /// "Maksimal satu job berat bersamaan" (`docs/TRD.md` 8): shared with the
    /// worker loop; the closed-room remainder job (6.7) runs under it.
    pub job_slot: boemi_worker::HeavyJobSlot,
    /// One results export at a time (`docs/TRD.md` 8). Separate from
    /// `job_slot` so an export never holds back the auto-submit sweeper.
    pub results_export_slot: Arc<tokio::sync::Semaphore>,
    /// How long an export waits for `results_export_slot` before `429`.
    pub results_export_wait: Duration,
    /// Per-route latency & status counters for `/metrics` (`docs/TRD.md` 8).
    pub metrics: Arc<crate::metrics::HttpMetrics>,
    /// Release check for the menu Sistem, cached 24 hours (ADR-09).
    pub update_checker: Arc<crate::services::admin::update_check::UpdateChecker>,
    /// Asisten AI (S16, ADR-20): secret box, guarded provider client, test
    /// rate limit, and the verified-test cache.
    pub ai: Arc<crate::ai::AiRuntime>,
}

impl AppState {
    pub const ROOM_LOOKUP_PER_MINUTE: u32 = 20;
    pub const AUTOSAVE_PER_SECOND: u32 = 5;
    pub const MONITOR_LOOKUP_PER_MINUTE: u32 = 20;
    pub const MONITOR_AUDIT_DEDUP: Duration = Duration::from_secs(30 * 60);
    /// Upper bound of remembered (user, room) pairs for the audit dedup.
    const MONITOR_AUDIT_DEDUP_CAPACITY: u64 = 50_000;
    pub const RESULTS_EXPORTS_AT_ONCE: usize = 1;
    pub const RESULTS_EXPORT_WAIT: Duration = Duration::from_secs(10);

    pub fn new(pool: PgPool, config: Config) -> Result<Self, StateError> {
        let hasher = PasswordHasher::new(config.argon2_max_concurrent)?;
        let login_limiter = match config.login_rate_limit_per_minute {
            0 => None,
            per_minute => Some(Arc::new(
                GovernorConfigBuilder::default()
                    .key_extractor(SmartIpKeyExtractor)
                    .period(Duration::from_secs(60) / per_minute)
                    .burst_size(per_minute)
                    .finish()
                    .ok_or(StateError::LoginLimiter)?,
            )),
        };
        let images = LocalImageStore::new(config.image_storage_dir.clone());
        let image_processor = ImageProcessor::new(config.image_max_bytes);
        let image_signer = ImageUrlSigner::from_config(config.image_url_signing_key.as_deref());
        let room_limits = RoomLimits {
            max_questions: config.room_max_questions as usize,
            max_options: config.room_max_options as usize,
        };
        let room_lookup_limiter = Arc::new(RateLimiter::keyed(Quota::per_minute(
            NonZeroU32::new(Self::ROOM_LOOKUP_PER_MINUTE).unwrap_or(NonZeroU32::MIN),
        )));
        let monitor_lookup_limiter = Arc::new(RateLimiter::keyed(Quota::per_minute(
            NonZeroU32::new(Self::MONITOR_LOOKUP_PER_MINUTE).unwrap_or(NonZeroU32::MIN),
        )));
        let monitor_audit_dedup = moka::future::Cache::builder()
            .max_capacity(Self::MONITOR_AUDIT_DEDUP_CAPACITY)
            .time_to_live(Self::MONITOR_AUDIT_DEDUP)
            .build();
        let autosave_limiter = Arc::new(RateLimiter::keyed(Quota::per_second(
            NonZeroU32::new(Self::AUTOSAVE_PER_SECOND).unwrap_or(NonZeroU32::MIN),
        )));
        let update_checker = Arc::new(crate::services::admin::update_check::UpdateChecker::new(
            &config,
        ));
        let monitor_streams = Arc::new(tokio::sync::Semaphore::new(
            usize::try_from(config.monitor_max_streams)
                .unwrap_or(usize::MAX)
                .min(tokio::sync::Semaphore::MAX_PERMITS),
        ));
        let ai = Arc::new(crate::ai::AiRuntime::new(&config));
        Ok(Self {
            ai,
            pool,
            config: Arc::new(config),
            hasher,
            sessions: SessionCache::new(),
            lockout: LockoutPolicy::default(),
            login_limiter,
            images,
            image_processor,
            image_signer,
            room_limits,
            room_lookup_limiter,
            monitor_lookup_limiter,
            monitor_audit_dedup,
            monitor_hub: crate::monitor_hub::RoomEventHub::new(),
            monitor_streams,
            monitor_heartbeat: crate::services::monitor::HEARTBEAT,
            autosave_limiter,
            job_slot: boemi_worker::HeavyJobSlot::new(),
            results_export_slot: Arc::new(tokio::sync::Semaphore::new(
                Self::RESULTS_EXPORTS_AT_ONCE,
            )),
            results_export_wait: Self::RESULTS_EXPORT_WAIT,
            metrics: crate::metrics::HttpMetrics::new(),
            update_checker,
        })
    }
}
