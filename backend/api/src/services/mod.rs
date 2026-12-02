//! Service layer: business flows that combine domain rules with repositories.
//! Role and ownership checks happen here, not in handlers (CLAUDE.md).

pub mod admin;
pub mod ai;
pub mod ai_generation;
pub mod attempts;
pub mod auth;
pub mod branding;
pub mod exam;
pub mod history;
pub mod housekeeping;
pub mod media;
pub mod monitor;
pub mod questions;
pub mod reports;
pub mod rooms;
pub mod setup;
