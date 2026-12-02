//! Argon2id password hashing (`docs/TRD.md` 7): OWASP parameters (19 MiB,
//! 2 iterations, 1 lane). Every hash costs 19 MiB, so at most
//! `ARGON2_MAX_CONCURRENT` hashes run at once (semaphore) and the CPU work
//! happens on the blocking pool.

use std::sync::Arc;

use argon2::{
    Algorithm, Argon2, Params, PasswordHash, PasswordHasher as _, PasswordVerifier, Version,
    password_hash::{SaltString, rand_core::OsRng},
};
use thiserror::Error;
use tokio::sync::Semaphore;

#[derive(Debug, Error)]
pub enum PasswordHashError {
    #[error("gagal menghitung hash password: {0}")]
    Hash(String),
    #[error("hash password di database tidak valid")]
    InvalidStoredHash,
    #[error("tugas hashing dibatalkan")]
    Cancelled,
}

#[derive(Clone)]
pub struct PasswordHasher {
    argon: Arc<Argon2<'static>>,
    permits: Arc<Semaphore>,
    /// Hash of a throwaway password, verified when the username does not
    /// exist so timing does not reveal which usernames are registered.
    dummy_hash: Arc<String>,
}

impl PasswordHasher {
    const MEMORY_KIB: u32 = 19 * 1024;
    const ITERATIONS: u32 = 2;
    const LANES: u32 = 1;

    /// `max_concurrent` comes from `ARGON2_MAX_CONCURRENT` (default 4).
    pub fn new(max_concurrent: usize) -> Result<Self, PasswordHashError> {
        let params = Params::new(Self::MEMORY_KIB, Self::ITERATIONS, Self::LANES, None)
            .map_err(|e| PasswordHashError::Hash(e.to_string()))?;
        let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        let dummy_hash = hash_sync(&argon, "boemi-dummy-password-for-timing")?;
        Ok(Self {
            argon: Arc::new(argon),
            permits: Arc::new(Semaphore::new(max_concurrent.max(1))),
            dummy_hash: Arc::new(dummy_hash),
        })
    }

    /// PHC string (`$argon2id$v=19$m=19456,t=2,p=1$...`).
    pub async fn hash(&self, password: &str) -> Result<String, PasswordHashError> {
        let _permit = self.acquire().await?;
        let argon = Arc::clone(&self.argon);
        let password = password.to_owned();
        tokio::task::spawn_blocking(move || hash_sync(&argon, &password))
            .await
            .map_err(|_| PasswordHashError::Cancelled)?
    }

    /// `Ok(true)` only when `password` matches `stored_hash`.
    pub async fn verify(
        &self,
        password: &str,
        stored_hash: &str,
    ) -> Result<bool, PasswordHashError> {
        let _permit = self.acquire().await?;
        let argon = Arc::clone(&self.argon);
        let password = password.to_owned();
        let stored_hash = stored_hash.to_owned();
        tokio::task::spawn_blocking(move || {
            let parsed = PasswordHash::new(&stored_hash)
                .map_err(|_| PasswordHashError::InvalidStoredHash)?;
            Ok(argon.verify_password(password.as_bytes(), &parsed).is_ok())
        })
        .await
        .map_err(|_| PasswordHashError::Cancelled)?
    }

    /// Burns the same CPU time as a real verification; always returns false.
    pub async fn verify_dummy(&self, password: &str) -> Result<bool, PasswordHashError> {
        let dummy = Arc::clone(&self.dummy_hash);
        self.verify(password, &dummy).await.map(|_| false)
    }

    async fn acquire(&self) -> Result<tokio::sync::OwnedSemaphorePermit, PasswordHashError> {
        Arc::clone(&self.permits)
            .acquire_owned()
            .await
            .map_err(|_| PasswordHashError::Cancelled)
    }
}

fn hash_sync(argon: &Argon2<'_>, password: &str) -> Result<String, PasswordHashError> {
    let salt = SaltString::generate(&mut OsRng);
    argon
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| PasswordHashError::Hash(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn hash_and_verify_round_trip() {
        let hasher = PasswordHasher::new(1).unwrap();
        let hash = hasher.hash("rahasia-kuat").await.unwrap();
        assert!(hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"));
        assert!(hasher.verify("rahasia-kuat", &hash).await.unwrap());
        assert!(!hasher.verify("rahasia-salah", &hash).await.unwrap());
        assert!(!hasher.verify_dummy("apa saja").await.unwrap());
    }

    #[tokio::test]
    async fn invalid_stored_hash_is_an_error_not_a_match() {
        let hasher = PasswordHasher::new(1).unwrap();
        assert!(matches!(
            hasher.verify("x", "bukan-hash").await,
            Err(PasswordHashError::InvalidStoredHash)
        ));
    }
}
