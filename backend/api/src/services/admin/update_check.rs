//! Release check for `/admin/system` (ADR-09, `docs/TRD.md` 5 and 16.1).
//!
//! `GET {UPDATE_CHECK_URL}?current=X.Y.Z` must answer with the manifest that
//! `build-release.sh` publishes next to every release:
//! `{"latest_version": "1.2.0", "release_url": "https://…", "released_at": "…"}`.
//! Only the installed version number is sent (query + `User-Agent`). The
//! result is cached in `moka` for 24 hours (1 hour after a failure) so the
//! menu Sistem never waits on the network more than once a day; the request
//! itself is bounded by a 5 second timeout and a 64 KiB body.

use std::time::{Duration, Instant};

use moka::{Expiry, future::Cache};

use boemi_infra::Config;
use serde::Deserialize;
use thiserror::Error;
use time::OffsetDateTime;

use crate::routes::admin::system::{UpdateCheckStatus, UpdateInfo};

pub const SUCCESS_TTL: Duration = Duration::from_secs(24 * 60 * 60);
pub const FAILURE_TTL: Duration = Duration::from_secs(60 * 60);
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
pub const MAX_BODY_BYTES: usize = 64 * 1024;

pub struct UpdateChecker {
    enabled: bool,
    source: Option<(reqwest::Client, String)>,
    current: String,
    /// One entry; `get_with` makes concurrent page loads share one fetch.
    cache: Cache<(), UpdateInfo>,
}

/// 24 hours for an answer, 1 hour after a failure.
struct TtlByStatus;

impl Expiry<(), UpdateInfo> for TtlByStatus {
    fn expire_after_create(&self, _: &(), info: &UpdateInfo, _: Instant) -> Option<Duration> {
        Some(if info.status == UpdateCheckStatus::Failed {
            FAILURE_TTL
        } else {
            SUCCESS_TTL
        })
    }
}

#[derive(Debug, Error)]
enum CheckError {
    #[error("permintaan gagal: {0}")]
    Http(#[from] reqwest::Error),
    #[error("status HTTP {0}")]
    Status(reqwest::StatusCode),
    #[error("respons lebih dari {MAX_BODY_BYTES} byte")]
    TooLarge,
    #[error("JSON tidak valid: {0}")]
    Json(#[from] serde_json::Error),
    #[error("versi tidak bisa dibandingkan: terpasang {current:?}, terbaru {latest:?}")]
    Version { current: String, latest: String },
}

#[derive(Debug, Deserialize)]
struct ReleaseManifest {
    latest_version: String,
    #[serde(default)]
    release_url: Option<String>,
}

impl UpdateChecker {
    pub fn new(config: &Config) -> Self {
        let source = config.update_check_url.as_ref().and_then(|url| {
            reqwest::Client::builder()
                .timeout(REQUEST_TIMEOUT)
                .connect_timeout(REQUEST_TIMEOUT)
                .redirect(reqwest::redirect::Policy::limited(5))
                .user_agent(format!("boemi/{}", config.app_version))
                .build()
                .map_err(|e| tracing::warn!(error = %e, "klien cek versi baru gagal dibuat"))
                .ok()
                .map(|client| (client, url.clone()))
        });
        Self {
            enabled: config.update_check,
            source,
            current: config.app_version.clone(),
            cache: Cache::builder()
                .max_capacity(1)
                .expire_after(TtlByStatus)
                .build(),
        }
    }

    pub async fn check(&self) -> UpdateInfo {
        if !self.enabled {
            return status_only(UpdateCheckStatus::Disabled);
        }
        let Some((client, url)) = &self.source else {
            return status_only(UpdateCheckStatus::NotConfigured);
        };
        self.cache.get_with((), self.fetch_info(client, url)).await
    }

    async fn fetch_info(&self, client: &reqwest::Client, url: &str) -> UpdateInfo {
        let checked_at = Some(OffsetDateTime::now_utc());
        match self.fetch(client, url).await {
            Ok((status, manifest)) => UpdateInfo {
                status,
                latest_version: Some(manifest.latest_version),
                release_url: manifest.release_url.filter(|u| u.starts_with("https://")),
                checked_at,
            },
            Err(e) => {
                tracing::warn!(error = %e, url = %url, "cek versi baru gagal");
                UpdateInfo {
                    status: UpdateCheckStatus::Failed,
                    latest_version: None,
                    release_url: None,
                    checked_at,
                }
            }
        }
    }

    async fn fetch(
        &self,
        client: &reqwest::Client,
        url: &str,
    ) -> Result<(UpdateCheckStatus, ReleaseManifest), CheckError> {
        let mut res = client
            .get(url)
            .query(&[("current", self.current.as_str())])
            .send()
            .await?;
        if !res.status().is_success() {
            return Err(CheckError::Status(res.status()));
        }
        if res
            .content_length()
            .is_some_and(|n| n > MAX_BODY_BYTES as u64)
        {
            return Err(CheckError::TooLarge);
        }
        let mut body = Vec::new();
        while let Some(chunk) = res.chunk().await? {
            if body.len() + chunk.len() > MAX_BODY_BYTES {
                return Err(CheckError::TooLarge);
            }
            body.extend_from_slice(&chunk);
        }
        let manifest: ReleaseManifest = serde_json::from_slice(&body)?;
        let status = compare(&self.current, &manifest.latest_version).ok_or_else(|| {
            CheckError::Version {
                current: self.current.clone(),
                latest: manifest.latest_version.clone(),
            }
        })?;
        Ok((status, manifest))
    }
}

fn status_only(status: UpdateCheckStatus) -> UpdateInfo {
    UpdateInfo {
        status,
        latest_version: None,
        release_url: None,
        checked_at: None,
    }
}

/// `MAJOR.MINOR.PATCH` with an optional `v` prefix and `-pre`/`+build`
/// suffix. A pre-release sorts before its release (`1.0.0-rc.1 < 1.0.0`);
/// two pre-releases of the same core are treated as equal.
fn parse(version: &str) -> Option<([u64; 3], bool)> {
    let v = version.trim().trim_start_matches('v');
    let v = v.split('+').next()?;
    let (core, pre) = match v.split_once('-') {
        Some((core, pre)) if !pre.is_empty() => (core, true),
        Some(_) => return None,
        None => (v, false),
    };
    let mut parts = core.split('.');
    let mut out = [0u64; 3];
    for slot in &mut out {
        *slot = parts.next()?.parse().ok()?;
    }
    parts.next().is_none().then_some((out, pre))
}

/// `None` when either side is not a version (e.g. a dev build).
pub fn compare(current: &str, latest: &str) -> Option<UpdateCheckStatus> {
    let (cur, cur_pre) = parse(current)?;
    let (new, new_pre) = parse(latest)?;
    let newer = new > cur || (new == cur && cur_pre && !new_pre);
    Some(if newer {
        UpdateCheckStatus::Available
    } else {
        UpdateCheckStatus::UpToDate
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use UpdateCheckStatus::{Available, UpToDate};

    #[test]
    fn compares_semver_cores() {
        assert_eq!(compare("1.0.0", "1.0.1"), Some(Available));
        assert_eq!(compare("1.9.0", "1.10.0"), Some(Available));
        assert_eq!(compare("1.2.3", "v2.0.0"), Some(Available));
        assert_eq!(compare("1.2.3", "1.2.3"), Some(UpToDate));
        assert_eq!(compare("1.3.0", "1.2.9"), Some(UpToDate));
    }

    #[test]
    fn pre_release_sorts_before_release() {
        assert_eq!(compare("1.0.0-rc.1", "1.0.0"), Some(Available));
        assert_eq!(compare("1.0.0", "1.0.0-rc.1"), Some(UpToDate));
        assert_eq!(compare("0.0.0-ci", "0.0.0-ci"), Some(UpToDate));
        assert_eq!(compare("1.0.0+build.5", "1.0.0"), Some(UpToDate));
    }

    /// TLS (rustls + webpki-roots) against a real HTTPS host: the request
    /// must get as far as parsing the body (an HTML page, so a JSON error).
    #[tokio::test]
    #[ignore = "butuh akses internet"]
    async fn https_channel_handshake_works() {
        let mut config = boemi_infra::Config::from_env().expect("DATABASE_URL untuk config");
        config.app_version = "1.0.0".into();
        config.update_check = true;
        config.update_check_url = Some("https://example.com/".into());
        let checker = UpdateChecker::new(&config);
        let (client, url) = checker.source.as_ref().expect("klien dibuat");
        match checker.fetch(client, url).await {
            Err(CheckError::Json(_)) => {}
            other => panic!("harus sampai tahap parsing JSON: {other:?}"),
        }
    }

    #[test]
    fn rejects_non_versions() {
        assert_eq!(compare("test", "1.0.0"), None);
        assert_eq!(compare("1.0", "1.0.0"), None);
        assert_eq!(compare("1.0.0", "1.0.0.1"), None);
        assert_eq!(compare("1.0.0", "1.0.0-"), None);
        assert_eq!(compare("1.0.0", ""), None);
    }
}
