//! Storage abstraction for question images, the school logo, and the login
//! background. The MVP ships only [`LocalImageStore`] (a directory on the
//! server, mounted as a Docker volume). A cloud backend can implement the same
//! trait later without touching business logic (`docs/TRD.md` 2).
//!
//! Callers must only hand already-compressed WebP bytes to the store; the
//! compression pipeline (`docs/TRD.md` 6.9) is implemented in a later slice.

use std::{
    future::Future,
    path::{Path, PathBuf},
};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ImageStoreError {
    #[error("kunci gambar tidak valid: {0:?}")]
    InvalidKey(String),
    #[error("gambar tidak ditemukan: {0}")]
    NotFound(String),
    #[error("gagal mengakses penyimpanan gambar: {0}")]
    Io(#[from] std::io::Error),
}

pub trait ImageStore: Send + Sync + 'static {
    /// Writes `bytes` under `key`, replacing any existing object.
    fn put(
        &self,
        key: &str,
        bytes: &[u8],
    ) -> impl Future<Output = Result<(), ImageStoreError>> + Send;

    /// Reads the object stored under `key`.
    fn get(&self, key: &str) -> impl Future<Output = Result<Vec<u8>, ImageStoreError>> + Send;

    /// Removes the object; deleting a missing key is not an error.
    fn delete(&self, key: &str) -> impl Future<Output = Result<(), ImageStoreError>> + Send;
}

/// Stores images as files below a root directory. Keys are relative paths such
/// as `questions/0192…/original.webp`; path traversal is rejected.
#[derive(Debug, Clone)]
pub struct LocalImageStore {
    root: PathBuf,
}

impl LocalImageStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn resolve(&self, key: &str) -> Result<PathBuf, ImageStoreError> {
        let valid = !key.is_empty()
            && !key.starts_with('/')
            && key
                .split('/')
                .all(|part| !part.is_empty() && part != "." && part != "..");
        if !valid {
            return Err(ImageStoreError::InvalidKey(key.to_owned()));
        }
        Ok(self.root.join(key))
    }
}

impl ImageStore for LocalImageStore {
    async fn put(&self, key: &str, bytes: &[u8]) -> Result<(), ImageStoreError> {
        let path = self.resolve(key)?;
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::write(path, bytes).await?;
        Ok(())
    }

    async fn get(&self, key: &str) -> Result<Vec<u8>, ImageStoreError> {
        let path = self.resolve(key)?;
        match tokio::fs::read(&path).await {
            Ok(bytes) => Ok(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                Err(ImageStoreError::NotFound(key.to_owned()))
            }
            Err(e) => Err(e.into()),
        }
    }

    async fn delete(&self, key: &str) -> Result<(), ImageStoreError> {
        let path = self.resolve(key)?;
        match tokio::fs::remove_file(&path).await {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn round_trips_bytes_and_rejects_traversal() {
        let dir = std::env::temp_dir().join(format!("boemi-imgstore-{}", std::process::id()));
        let store = LocalImageStore::new(&dir);

        store.put("q/a.webp", b"hello").await.unwrap();
        assert_eq!(store.get("q/a.webp").await.unwrap(), b"hello");
        store.delete("q/a.webp").await.unwrap();
        assert!(matches!(
            store.get("q/a.webp").await,
            Err(ImageStoreError::NotFound(_))
        ));
        assert!(matches!(
            store.get("../etc/passwd").await,
            Err(ImageStoreError::InvalidKey(_))
        ));
        assert!(matches!(
            store.get("/abs").await,
            Err(ImageStoreError::InvalidKey(_))
        ));

        tokio::fs::remove_dir_all(&dir).await.unwrap();
    }
}
