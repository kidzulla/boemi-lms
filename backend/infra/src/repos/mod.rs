//! SQLx repositories. Queries are checked at compile time against
//! `backend/.sqlx` (`make sqlx-prepare`).

pub mod ai_config;
pub mod ai_generation_images;
pub mod ai_generations;
pub mod ai_usage;
pub mod attempts;
pub mod audit;
pub mod classes;
pub mod images;
pub mod monitor;
pub mod questions;
pub mod reports;
pub mod rooms;
pub mod school_profile;
pub mod sessions;
pub mod subjects;
pub mod teaching_assignments;
pub mod users;

/// Converts a database error into a sqlx error so repositories can keep one
/// error type; the API layer maps `sqlx::Error` to `INTERNAL_ERROR`.
pub(crate) fn decode_error(message: impl Into<String>) -> sqlx::Error {
    sqlx::Error::Decode(message.into().into())
}
