//! Outbound HTTP to the AI provider with the SSRF guard of `docs/TRD.md` 7
//! (K7): only `https://`, never a loopback/private/link-local/metadata
//! address.
//!
//! The address check runs inside the DNS resolver the client connects
//! through, so the checked IP is the IP that gets used (no DNS-rebinding gap
//! between "check" and "connect"). A host written as an IP literal never
//! reaches the resolver, so [`validate_base_url`] and the redirect policy
//! check literals themselves.

use std::{
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::Duration,
};

use boemi_domain::ai::{ConnectionFailure, is_forbidden_ip};
use reqwest::{
    Url,
    dns::{Addrs, Name, Resolve, Resolving},
    redirect,
};

/// Largest provider response read into memory.
pub const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;
/// Redirects followed per request, same host only.
pub const MAX_REDIRECTS: usize = 3;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
pub const BASE_URL_MAX_CHARS: usize = 500;

#[derive(Debug, thiserror::Error)]
#[error("alamat tujuan ditolak: jaringan lokal atau privat")]
struct ForbiddenAddress;

/// Resolves through the system resolver and rejects the lookup when any
/// answer is a forbidden address.
#[derive(Debug, Clone, Copy)]
struct GuardedResolver;

impl Resolve for GuardedResolver {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let host = name.as_str().to_owned();
            let addrs: Vec<SocketAddr> =
                tokio::net::lookup_host((host.as_str(), 0)).await?.collect();
            if addrs.is_empty() || addrs.iter().any(|addr| is_forbidden_ip(addr.ip())) {
                return Err(Box::new(ForbiddenAddress) as Box<dyn std::error::Error + Send + Sync>);
            }
            Ok(Box::new(addrs.into_iter()) as Addrs)
        })
    }
}

/// `true` when the URL may be contacted at all: `https`, a host, no
/// credentials in the URL, and not an IP literal in a forbidden range.
fn is_allowed_target(url: &Url) -> bool {
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    // The URL parser has already normalised numeric spellings (`2130706433`,
    // `0x7f.0.0.1`) to dotted IPv4, and writes IPv6 in brackets.
    let literal = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = literal.parse::<IpAddr>() {
        return !is_forbidden_ip(ip);
    }
    let domain = host.trim_end_matches('.').to_ascii_lowercase();
    !(domain.is_empty() || domain == "localhost" || domain.ends_with(".localhost"))
}

/// Normalises a Custom endpoint typed by the super admin (FR-77): trimmed,
/// no trailing slash, no query or fragment. Anything not contactable is
/// answered as `unreachable`, the same reason a dead endpoint gets.
pub fn validate_base_url(raw: &str) -> Result<String, ConnectionFailure> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().count() > BASE_URL_MAX_CHARS {
        return Err(ConnectionFailure::Unreachable);
    }
    let url = Url::parse(trimmed).map_err(|_| ConnectionFailure::Unreachable)?;
    if !is_allowed_target(&url) || url.query().is_some() || url.fragment().is_some() {
        return Err(ConnectionFailure::Unreachable);
    }
    Ok(url.as_str().trim_end_matches('/').to_owned())
}

/// Follows at most [`MAX_REDIRECTS`] redirects and only to the same host over
/// `https`: another host would receive the API key header.
fn redirect_policy() -> redirect::Policy {
    redirect::Policy::custom(|attempt| {
        // Same origin: host and port. Another port on the same host is
        // another service, which must not receive the API key header.
        let same_host = attempt.previous().first().is_some_and(|first| {
            first.host_str() == attempt.url().host_str()
                && first.port_or_known_default() == attempt.url().port_or_known_default()
        });
        if attempt.previous().len() > MAX_REDIRECTS
            || !same_host
            || !is_allowed_target(attempt.url())
        {
            attempt.stop()
        } else {
            attempt.follow()
        }
    })
}

/// The guarded client used in production.
pub fn guarded_client(app_version: &str, timeout: Duration) -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(timeout)
        .connect_timeout(CONNECT_TIMEOUT.min(timeout))
        .redirect(redirect_policy())
        .dns_resolver(Arc::new(GuardedResolver))
        // A proxy from HTTP(S)_PROXY would resolve the name itself and so
        // bypass the resolver check above.
        .no_proxy()
        .https_only(true)
        // No installation identity leaves the server (`docs/TRD.md` 7).
        .user_agent(format!("boemi/{app_version}"))
        .build()
}

/// Tests only (`Config::ai_base_url_override`): plain HTTP to the fake
/// provider on `127.0.0.1`, no redirects.
pub fn unguarded_test_client(timeout: Duration) -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(timeout)
        .redirect(redirect::Policy::none())
        .build()
}

/// Reads at most [`MAX_BODY_BYTES`]; a larger body is treated as a failed read.
pub async fn read_limited(mut res: reqwest::Response) -> Result<Vec<u8>, reqwest::Error> {
    let mut body = Vec::new();
    while let Some(chunk) = res.chunk().await? {
        if body.len() + chunk.len() > MAX_BODY_BYTES {
            // Stop reading; the caller sees a truncated, unparseable body.
            body.clear();
            break;
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_public_https_and_normalises_it() {
        assert_eq!(
            validate_base_url("  https://ai.contoh.com/v1/ ").unwrap(),
            "https://ai.contoh.com/v1"
        );
        assert_eq!(
            validate_base_url("https://ai.contoh.com:8443/openai/v1").unwrap(),
            "https://ai.contoh.com:8443/openai/v1"
        );
    }

    #[test]
    fn rejects_everything_that_is_not_public_https() {
        for bad in [
            "",
            "ai.contoh.com/v1",
            "http://ai.contoh.com/v1",
            "ftp://ai.contoh.com",
            "file:///etc/passwd",
            "https://localhost/v1",
            "https://api.localhost/v1",
            "https://127.0.0.1/v1",
            "https://10.0.0.5:8080/v1",
            "https://192.168.1.20/v1",
            "https://169.254.169.254/latest/meta-data",
            "https://[::1]/v1",
            "https://[fd00::1]/v1",
            "https://[::ffff:10.0.0.1]/v1",
            "https://user:pass@ai.contoh.com/v1",
            "https://ai.contoh.com/v1?key=1",
            "https://ai.contoh.com/v1#frag",
            // Decimal and hex spellings of 127.0.0.1 are parsed as IPv4 by the URL parser.
            "https://2130706433/v1",
            "https://0x7f.0.0.1/v1",
        ] {
            assert_eq!(
                validate_base_url(bad),
                Err(ConnectionFailure::Unreachable),
                "{bad} must be rejected"
            );
        }
    }

    #[test]
    fn rejects_overlong_input() {
        let long = format!("https://ai.contoh.com/{}", "a".repeat(BASE_URL_MAX_CHARS));
        assert_eq!(
            validate_base_url(&long),
            Err(ConnectionFailure::Unreachable)
        );
    }

    #[tokio::test]
    async fn resolver_rejects_names_that_point_at_loopback() {
        let name: Name = "localhost".parse().unwrap();
        let result = GuardedResolver.resolve(name).await;
        assert!(result.is_err(), "localhost resolves to a forbidden address");
    }

    #[tokio::test]
    async fn guarded_client_refuses_plain_http_and_private_literals() {
        let client = guarded_client("test", Duration::from_secs(2)).unwrap();
        assert!(client.get("http://example.com/").send().await.is_err());
        assert!(client.get("https://localhost/").send().await.is_err());
    }
}
