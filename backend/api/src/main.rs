//! `boemi-api`: boots tracing, config, database (with migrations), the
//! in-process worker, and the HTTP server.

use std::time::Duration;

use anyhow::Context;
use boemi_api::{AppState, build_router};
use boemi_infra::{AppEnv, Config};
use tokio::net::TcpListener;
use tracing_subscriber::{EnvFilter, fmt, prelude::*};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config = Config::from_env().context("konfigurasi tidak valid")?;
    init_tracing(config.app_env);
    tracing::info!(version = %config.app_version, env = ?config.app_env, "starting boemi-api");

    let pool = boemi_infra::connect(&config.database_url, config.db_pool_max)
        .await
        .context("tidak bisa terhubung ke database")?;
    boemi_infra::run_migrations(&pool)
        .await
        .context("migrasi gagal")?;

    let addr = config.http_addr.clone();
    let state = AppState::new(pool, config).context("state aplikasi gagal dibuat")?;
    // Generate requests a previous process left running have no task any
    // more (`docs/TRD.md` 6.14): they fail as `interrupted`, quota untouched.
    match boemi_api::services::ai_generation::recover_interrupted(
        &state.pool,
        time::OffsetDateTime::now_utc(),
    )
    .await
    {
        Ok(0) => {}
        Ok(interrupted) => {
            tracing::warn!(
                interrupted,
                "permintaan generate soal terputus oleh restart"
            );
        }
        Err(error) => tracing::warn!(%error, "pemulihan permintaan generate soal gagal"),
    }
    let worker = boemi_worker::spawn_with_slot(
        Duration::from_secs(state.config.sweeper_interval_seconds),
        sweep_job(&state),
        state.job_slot.clone(),
    );
    if let Some(limiter) = state.login_limiter.clone() {
        spawn_limiter_cleanup(limiter);
    }
    spawn_keyed_limiter_cleanup(state.room_lookup_limiter.clone());
    spawn_keyed_limiter_cleanup(state.autosave_limiter.clone());
    spawn_keyed_limiter_cleanup(state.ai.test_limiter.clone());
    spawn_keyed_limiter_cleanup(state.ai.generate_limiter.clone());
    if let Some(metrics_addr) = state.config.metrics_addr.clone() {
        spawn_metrics_listener(metrics_addr, state.clone()).await;
    }
    spawn_housekeeping(&state);
    let app = build_router(state);
    let listener = TcpListener::bind(&addr)
        .await
        .with_context(|| format!("tidak bisa bind ke {addr}"))?;
    tracing::info!(%addr, "listening");

    // ConnectInfo gives the login rate limiter a peer IP when no proxy header is present.
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .context("server berhenti dengan error")?;

    worker.shutdown().await;
    tracing::info!("bye");
    Ok(())
}

/// The auto-submit sweeper (`docs/TRD.md` 6.6) as a worker job: every open
/// attempt past `deadline_at` (+ grace) ends with `time_up` through the one
/// `finalize_attempt`; then (S7, 6.7) whatever a big close left open in a
/// `closed` room ends with `room_closed`.
///
/// The closure holds the whole state so the sweeper can publish monitor
/// events (S13, `docs/TRD.md` 6.11) after its batches commit.
fn sweep_job(state: &AppState) -> boemi_worker::SweepJob {
    let state = state.clone();
    let grace = state.config.autosave_grace_seconds;
    std::sync::Arc::new(move || {
        let state = state.clone();
        Box::pin(async move {
            let now = time::OffsetDateTime::now_utc();
            let report = boemi_api::services::attempts::sweep_due_and_publish(&state, now, grace)
                .await
                .map_err(|e| -> boemi_worker::JobError { e.message.into() })?;
            let closed = boemi_api::services::attempts::finalize_closed_rooms(&state.pool, now)
                .await
                .map_err(|e| -> boemi_worker::JobError { e.message.into() })?;
            Ok(report.finalized + closed)
        })
    })
}

/// `/metrics` on its own internal listener (`METRICS_ADDR`, TRD 8): Caddy
/// never proxies it, and the default address is loopback inside the container.
async fn spawn_metrics_listener(addr: String, state: AppState) {
    // Metrics are optional: a busy port must never keep the exam API down.
    let listener = match TcpListener::bind(&addr).await {
        Ok(listener) => listener,
        Err(error) => {
            tracing::warn!(%addr, %error, "listener metrics tidak aktif");
            return;
        }
    };
    tracing::info!(%addr, "metrics listening");
    tokio::spawn(async move {
        if let Err(error) = axum::serve(listener, boemi_api::metrics::router(state)).await {
            tracing::error!(%error, "listener metrics berhenti");
        }
    });
}

/// Hourly housekeeping (ops, `docs/TRD.md` 8): drop expired sessions and keep
/// the next monthly `audit_logs` partitions in place. Light work, so it does
/// not take the heavy-job slot.
fn spawn_housekeeping(state: &AppState) {
    let pool = state.pool.clone();
    let state = state.clone();
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(3600));
        loop {
            ticker.tick().await;
            let now = time::OffsetDateTime::now_utc();
            // Generate requests whose task is gone (S18); the teacher's own
            // requests trigger the same sweep, this covers the idle case.
            if let Err(error) = boemi_api::services::ai_generation::reap_stale(&state, now).await {
                tracing::warn!(%error, "penyapu permintaan generate soal gagal");
            }
            match boemi_api::services::housekeeping::run(&pool, &state.images, now).await {
                Ok(report) => tracing::info!(
                    sessions_deleted = report.sessions_deleted,
                    partitions_created = report.partitions_created,
                    ai_confirmations_expired = report.ai_confirmations_expired,
                    ai_drafts_cleared = report.ai_drafts_cleared,
                    ai_figures_deleted = report.ai_figures_deleted,
                    "housekeeping selesai"
                ),
                Err(error) => tracing::warn!(%error, "housekeeping gagal"),
            }
        }
    });
}

/// The login limiter keeps one bucket per IP; drop idle ones every minute so
/// memory stays bounded on the 2 GB server.
fn spawn_limiter_cleanup(limiter: std::sync::Arc<boemi_api::state::LoginLimiter>) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(60));
        loop {
            ticker.tick().await;
            limiter.limiter().retain_recent();
        }
    });
}

/// Same for the per-student / per-attempt limiters (S5).
fn spawn_keyed_limiter_cleanup(limiter: std::sync::Arc<boemi_api::state::KeyedLimiter>) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(60));
        loop {
            ticker.tick().await;
            limiter.retain_recent();
        }
    });
}

/// JSON logs outside development (`docs/TRD.md` 8); pretty logs locally.
fn init_tracing(env: AppEnv) {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,boemi=debug"));
    let registry = tracing_subscriber::registry().with(filter);
    if env == AppEnv::Development {
        registry.with(fmt::layer()).init();
    } else {
        registry
            .with(fmt::layer().json().flatten_event(true))
            .init();
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sig) => {
                sig.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutdown signal received");
}
