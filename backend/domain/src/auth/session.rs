//! Session lifetime (`docs/TRD.md` 7): TTL 12 jam yang digeser saat aktif.

use time::{Duration, OffsetDateTime};

/// Expiry for a session created at `now`.
pub fn session_expiry(now: OffsetDateTime, ttl: Duration) -> OffsetDateTime {
    now + ttl
}

/// Whether to push `expires_at` forward: only once less than half the TTL is
/// left, so an active user keeps the session without a write on every request.
pub fn should_extend(expires_at: OffsetDateTime, now: OffsetDateTime, ttl: Duration) -> bool {
    expires_at > now && expires_at - now < ttl / 2
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    const NOW: OffsetDateTime = datetime!(2026-01-10 08:00 UTC);
    const TTL: Duration = Duration::hours(12);

    #[test]
    fn expiry_is_now_plus_ttl() {
        assert_eq!(session_expiry(NOW, TTL), datetime!(2026-01-10 20:00 UTC));
    }

    #[test]
    fn extends_only_in_second_half_of_lifetime() {
        let expires_at = session_expiry(NOW, TTL);
        assert!(!should_extend(expires_at, NOW, TTL));
        assert!(!should_extend(expires_at, NOW + Duration::hours(5), TTL));
        assert!(should_extend(expires_at, NOW + Duration::hours(7), TTL));
        // Sudah kedaluwarsa: tidak diperpanjang.
        assert!(!should_extend(expires_at, NOW + Duration::hours(13), TTL));
    }
}
