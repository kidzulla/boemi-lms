//! In-process session cache (`docs/TRD.md` 7): 60 seconds per token so the
//! database is not hit on every request. Logout and password reset remove
//! entries eagerly; deactivation by the super admin (S2) calls
//! [`SessionCache::invalidate_user`].

use std::time::Duration;

use boemi_domain::auth::{AccountStatus, Role};
use moka::future::Cache;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::session_token::TokenHash;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedSession {
    pub user_id: Uuid,
    pub username: String,
    pub full_name: String,
    pub role: Role,
    pub status: AccountStatus,
    pub class_id: Option<Uuid>,
    pub expires_at: OffsetDateTime,
}

#[derive(Clone)]
pub struct SessionCache {
    inner: Cache<TokenHash, CachedSession>,
}

impl SessionCache {
    pub const TTL: Duration = Duration::from_secs(60);
    const MAX_ENTRIES: u64 = 10_000;

    pub fn new() -> Self {
        Self {
            inner: Cache::builder()
                .max_capacity(Self::MAX_ENTRIES)
                .time_to_live(Self::TTL)
                .build(),
        }
    }

    pub async fn get(&self, token_hash: &TokenHash) -> Option<CachedSession> {
        self.inner.get(token_hash).await
    }

    pub async fn insert(&self, token_hash: TokenHash, session: CachedSession) {
        self.inner.insert(token_hash, session).await;
    }

    pub async fn remove(&self, token_hash: &TokenHash) {
        self.inner.invalidate(token_hash).await;
    }

    /// Drops every cached session of one user (password reset, deactivation).
    pub async fn invalidate_user(&self, user_id: Uuid) {
        // The cache is small (one entry per active session), so a scan is
        // cheaper than enabling predicate-based invalidation.
        let stale: Vec<TokenHash> = self
            .inner
            .iter()
            .filter(|(_, s)| s.user_id == user_id)
            .map(|(k, _)| *k)
            .collect();
        for key in stale {
            self.inner.invalidate(&key).await;
        }
    }
}

impl Default for SessionCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(user_id: Uuid) -> CachedSession {
        CachedSession {
            user_id,
            username: "x".into(),
            full_name: "X".into(),
            role: Role::Student,
            status: AccountStatus::Active,
            class_id: None,
            expires_at: OffsetDateTime::now_utc(),
        }
    }

    #[tokio::test]
    async fn invalidate_user_removes_only_that_users_sessions() {
        let cache = SessionCache::new();
        let (a, b) = (Uuid::now_v7(), Uuid::now_v7());
        cache.insert([1; 32], session(a)).await;
        cache.insert([2; 32], session(a)).await;
        cache.insert([3; 32], session(b)).await;
        cache.inner.run_pending_tasks().await;
        cache.invalidate_user(a).await;
        assert!(cache.get(&[1; 32]).await.is_none());
        assert!(cache.get(&[2; 32]).await.is_none());
        assert!(cache.get(&[3; 32]).await.is_some());
    }
}
