//! Hourly housekeeping (ops, `docs/TRD.md` 8): expired sessions are deleted
//! and the next monthly `audit_logs` partitions are created ahead of time so
//! new rows never pile up in `audit_logs_default`. Since S18 it also ends
//! unanswered AI relevance warnings and empties AI drafts older than 24
//! hours (K8, `docs/TRD.md` 6.14), and since S20 deletes the diagrams of
//! drafts nobody saved (K16, `docs/TRD.md` 6.16).
//!
//! Old partitions are kept: the TRD does not set a retention period yet.

use boemi_infra::{
    ImageStore,
    repos::{audit, sessions},
};
use sqlx::PgPool;
use time::OffsetDateTime;

/// How many months ahead partitions are prepared.
pub const PARTITION_MONTHS_AHEAD: u8 = 2;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct HousekeepingReport {
    pub sessions_deleted: u64,
    pub partitions_created: u64,
    /// "Sebagian relevan" warnings nobody answered within 10 minutes (S18).
    pub ai_confirmations_expired: u64,
    /// Requests whose drafts passed the 24 hours of K8 (S18).
    pub ai_drafts_cleared: u64,
    /// Draft diagrams nobody saved, deleted with their files (S20, K16).
    pub ai_figures_deleted: u64,
}

pub async fn run(
    pool: &PgPool,
    images: &impl ImageStore,
    now: OffsetDateTime,
) -> Result<HousekeepingReport, sqlx::Error> {
    let sessions_deleted = sessions::delete_expired(pool, now).await?;
    let mut partitions_created = 0;
    for partition in audit::upcoming_partitions(now, PARTITION_MONTHS_AHEAD) {
        if audit::ensure_partition(pool, &partition).await? {
            tracing::info!(partition = %partition.name, "partisi audit_logs dibuat");
            partitions_created += 1;
        }
    }
    let (ai_confirmations_expired, ai_drafts_cleared) =
        super::ai_generation::housekeep(pool, now).await?;
    // After the drafts are emptied, so their diagrams go in the same run.
    let ai_figures_deleted = super::ai_generation::delete_unused_figures(pool, images).await?;
    Ok(HousekeepingReport {
        sessions_deleted,
        partitions_created,
        ai_confirmations_expired,
        ai_drafts_cleared,
        ai_figures_deleted,
    })
}
