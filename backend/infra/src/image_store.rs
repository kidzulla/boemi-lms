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
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        // A question image lives alone in `questions/<sha256>/`: drop the
        // folder once its last file is gone, so deleted pictures leave nothing
        // behind. `remove_dir` refuses a folder that still has files.
        if let Some(parent) = path.parent().filter(|parent| *parent != self.root) {
            let _ = tokio::fs::remove_dir(parent).await;
        }
        Ok(())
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

    #[tokio::test]
    async fn deleting_the_last_file_drops_its_folder_but_never_the_root() {
        let dir = std::env::temp_dir().join(format!("boemi-imgstore-dir-{}", std::process::id()));
        let store = LocalImageStore::new(&dir);

        store.put("questions/abc/full.webp", b"a").await.unwrap();
        store.put("questions/abc/thumb.webp", b"b").await.unwrap();
        store.delete("questions/abc/thumb.webp").await.unwrap();
        assert!(dir.join("questions/abc").is_dir(), "masih ada full.webp");
        store.delete("questions/abc/full.webp").await.unwrap();
        assert!(!dir.join("questions/abc").exists());
        // Deleting again, or a key that was never there, stays quiet.
        store.delete("questions/abc/full.webp").await.unwrap();

        store.put("logo.webp", b"c").await.unwrap();
        store.delete("logo.webp").await.unwrap();
        assert!(dir.is_dir(), "folder akar tidak ikut dihapus");
        // The folder is made again on the next write.
        store.put("questions/abc/full.webp", b"d").await.unwrap();
        assert_eq!(store.get("questions/abc/full.webp").await.unwrap(), b"d");

        tokio::fs::remove_dir_all(&dir).await.unwrap();
    }
}
