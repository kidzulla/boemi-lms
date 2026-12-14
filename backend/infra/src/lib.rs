//! Infrastructure adapters: environment config, SQLx pool + migrations,
//! password hashing, session tokens/cache, repositories, and the local-disk
//! [`ImageStore`]. Business rules never live here.

pub mod config;
pub mod db;
pub mod figure_raster;
pub mod image_processor;
pub mod image_store;
pub mod image_url_signer;
pub mod password;
pub mod repos;
pub mod session_cache;
pub mod session_token;

pub use config::{AppEnv, Config, ConfigError};
pub use db::{DbError, connect, run_migrations};
pub use image_processor::{
    ImageProcessError, ImageProcessor, ProcessedImage, ProcessedLogo, ProcessedQuestionImage,
};
pub use image_store::{ImageStore, ImageStoreError, LocalImageStore};
pub use image_url_signer::{ImageUrlSigner, SIGNED_URL_TTL_SECS, SignedImageUrl};
pub use password::{PasswordHashError, PasswordHasher};
pub use session_cache::{CachedSession, SessionCache};
pub use session_token::{SessionToken, TokenHash, hash_token};
