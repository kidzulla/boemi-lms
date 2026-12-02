//! Brute-force lockout (`docs/TRD.md` 7): after `max_failures` wrong
//! passwords the account is locked for `lock_for`. Pure state transitions;
//! the repository persists [`LockoutState`] on `users`.

use time::{Duration, OffsetDateTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockoutPolicy {
    pub max_failures: u32,
    pub lock_for: Duration,
}

impl Default for LockoutPolicy {
    /// 10 kali gagal → dikunci 15 menit (acceptance criteria S1).
    fn default() -> Self {
        Self {
            max_failures: 10,
            lock_for: Duration::minutes(15),
        }
    }
}

/// Persisted counters: `users.failed_login_count` + `users.locked_until`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LockoutState {
    pub failed_count: u32,
    pub locked_until: Option<OffsetDateTime>,
}

impl LockoutState {
    pub fn new(failed_count: u32, locked_until: Option<OffsetDateTime>) -> Self {
        Self {
            failed_count,
            locked_until,
        }
    }

    /// True while a lock is in force at `now`.
    pub fn is_locked(&self, now: OffsetDateTime) -> bool {
        self.locked_until.is_some_and(|until| until > now)
    }

    /// Next state after a wrong password at `now`. A lock that already
    /// expired is forgotten first, so the counter restarts from zero.
    pub fn after_failure(&self, policy: &LockoutPolicy, now: OffsetDateTime) -> Self {
        let expired = self.locked_until.is_some_and(|until| until <= now);
        let failed_count = if expired { 1 } else { self.failed_count + 1 };
        let locked_until = if failed_count >= policy.max_failures {
            Some(now + policy.lock_for)
        } else {
            None
        };
        Self {
            failed_count,
            locked_until,
        }
    }

    /// Next state after a successful login: everything cleared.
    pub fn after_success(&self) -> Self {
        Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    const NOW: OffsetDateTime = datetime!(2026-01-10 08:00 UTC);

    #[test]
    fn tenth_failure_locks_for_fifteen_minutes() {
        let policy = LockoutPolicy::default();
        let mut state = LockoutState::default();
        for i in 1..=9 {
            state = state.after_failure(&policy, NOW);
            assert_eq!(state.failed_count, i);
            assert!(!state.is_locked(NOW), "belum terkunci di gagal ke-{i}");
        }
        state = state.after_failure(&policy, NOW);
        assert_eq!(state.failed_count, 10);
        assert_eq!(state.locked_until, Some(NOW + Duration::minutes(15)));
        assert!(state.is_locked(NOW));
        assert!(state.is_locked(NOW + Duration::minutes(14)));
        assert!(!state.is_locked(NOW + Duration::minutes(15)));
    }

    #[test]
    fn failure_after_expired_lock_restarts_counter() {
        let policy = LockoutPolicy::default();
        let locked = LockoutState::new(10, Some(NOW));
        let later = NOW + Duration::minutes(20);
        let next = locked.after_failure(&policy, later);
        assert_eq!(next.failed_count, 1);
        assert_eq!(next.locked_until, None);
    }

    #[test]
    fn success_clears_everything() {
        let state = LockoutState::new(7, None).after_success();
        assert_eq!(state, LockoutState::default());
    }
}
