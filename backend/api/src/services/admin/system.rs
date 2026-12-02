//! `GET /admin/system` (ADR-09, `docs/TRD.md` 5): installed version, last
//! backup (markers written by `backup.sh`), free disk, and the release check.

use std::path::Path;

use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use crate::{
    routes::admin::system::{BackupStatus, DiskUsage, SystemResponse},
    state::AppState,
};

pub async fn get(state: &AppState) -> SystemResponse {
    let config = &state.config;
    let backup = read_backup_status(&config.backup_dir).await;
    let disk_dir = config.image_storage_dir.clone();
    let disk = tokio::task::spawn_blocking(move || disk_usage(&disk_dir))
        .await
        .ok()
        .flatten();
    SystemResponse {
        app_version: config.app_version.clone(),
        server_now: OffsetDateTime::now_utc(),
        backup,
        disk,
        update: state.update_checker.check().await,
    }
}

/// `backup.sh` writes one RFC 3339 UTC line to `last-success` after every
/// good run and to `last-failure` when a run fails (removed on the next
/// success). The folder is mounted read-only into the container.
pub async fn read_backup_status(dir: &Path) -> BackupStatus {
    let readable = tokio::fs::metadata(dir).await.is_ok_and(|m| m.is_dir());
    BackupStatus {
        last_success_at: read_marker(&dir.join("last-success")).await,
        last_failure_at: read_marker(&dir.join("last-failure")).await,
        readable,
    }
}

async fn read_marker(path: &Path) -> Option<OffsetDateTime> {
    let text = tokio::fs::read_to_string(path).await.ok()?;
    OffsetDateTime::parse(text.trim(), &Rfc3339).ok()
}

/// Free space of the filesystem holding the image volume (the server disk
/// in the Docker setup). `None` when the path cannot be inspected.
pub fn disk_usage(path: &Path) -> Option<DiskUsage> {
    let stat = rustix::fs::statvfs(path).ok()?;
    let block = stat.f_frsize;
    let total = stat.f_blocks.checked_mul(block)?;
    let free = stat.f_bavail.checked_mul(block)?;
    if total == 0 {
        return None;
    }
    let used = total.saturating_sub(free);
    let used_percent = u8::try_from(used.saturating_mul(100) / total).unwrap_or(100);
    Some(DiskUsage {
        total_bytes: total,
        free_bytes: free,
        used_percent,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_usage_of_temp_dir_is_sane() {
        let d = disk_usage(&std::env::temp_dir()).expect("statvfs temp dir");
        assert!(d.total_bytes > 0 && d.free_bytes <= d.total_bytes);
        assert!(d.used_percent <= 100);
    }

    #[test]
    fn missing_path_has_no_disk_usage() {
        assert!(disk_usage(Path::new("/tidak/ada/sama/sekali")).is_none());
    }
}
