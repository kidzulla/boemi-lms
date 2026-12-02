//! PostgreSQL connection pool and embedded migrations.
//!
//! Migrations live in `backend/migrations` and are compiled into the binary, so
//! the app upgrades its own schema on start (`upgrade.sh` relies on this).

use std::time::Duration;

use sqlx::postgres::{PgPool, PgPoolOptions};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("gagal terhubung ke database: {0}")]
    Connect(#[source] sqlx::Error),
    #[error("migrasi database gagal: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
}

/// Embedded migrations from `backend/migrations` (append-only, see CLAUDE.md).
pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../migrations");

/// Opens a pool capped at `max_connections` (TRD budget: 15 on a 2 GB server).
pub async fn connect(database_url: &str, max_connections: u32) -> Result<PgPool, DbError> {
    PgPoolOptions::new()
        .max_connections(max_connections)
        .acquire_timeout(Duration::from_secs(5))
        .connect(database_url)
        .await
        .map_err(DbError::Connect)
}

/// Applies pending migrations. Safe to call on every start; sqlx records the
/// applied versions in `_sqlx_migrations`.
pub async fn run_migrations(pool: &PgPool) -> Result<(), DbError> {
    MIGRATOR.run(pool).await?;
    tracing::info!(
        migrations = MIGRATOR.iter().count(),
        "database migrations applied"
    );
    Ok(())
}
