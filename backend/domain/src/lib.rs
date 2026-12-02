//! Pure business logic for Boemi LMS. No I/O lives here: no database, no clock,
//! no filesystem. Everything takes plain values and returns plain values so it
//! can be unit tested without infrastructure.
//!
//! Slices add modules here (`room_status`, `grading`, `violations`, ...).

pub mod admin;
pub mod admin_bulk;
pub mod ai;
pub mod auth;
pub mod branding;
pub mod error;
pub mod exam;
pub mod grading;
pub mod monitor;
pub mod reports;
pub mod rooms;
pub mod setup;

pub use error::{DomainError, ErrorCode, FieldError};
