//! Super admin endpoints under `/admin/*` (`docs/TRD.md` 5, 6.10). Every
//! handler takes `RequireRole<SuperAdmin>`; business rules live in
//! `services::admin`.

pub mod ai;
pub mod classes;
pub mod proctors;
pub mod school_profile;
pub mod students;
pub mod subjects;
pub mod summary;
pub mod system;
pub mod teachers;
pub mod teaching;

use axum::Router;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::state::AppState;

pub const DEFAULT_PER_PAGE: u32 = 20;
pub const MAX_PER_PAGE: u32 = 100;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(summary::router())
        .merge(system::router())
        .merge(classes::router())
        .merge(subjects::router())
        .merge(teaching::router())
        .merge(teachers::router())
        .merge(proctors::router())
        .merge(students::router())
        .merge(school_profile::router())
        .merge(ai::router())
}

/// Filter status kelas/mapel (ADR-13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ArchiveFilter {
    #[default]
    Active,
    Archived,
    All,
}

/// Filter status akun (FR-47).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AccountFilter {
    #[default]
    Active,
    Inactive,
    All,
}

/// Query daftar kelas/mapel.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ArchiveListQuery {
    /// `active` (default), `archived`, atau `all`.
    pub status: Option<ArchiveFilter>,
    /// Cari berdasarkan nama (tidak peka huruf besar).
    pub q: Option<String>,
    /// Halaman, mulai dari 1.
    pub page: Option<u32>,
    /// Baris per halaman, default 20, maks 100.
    pub per_page: Option<u32>,
}

/// Query daftar guru.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AccountListQuery {
    /// `active` (default), `inactive`, atau `all`.
    pub status: Option<AccountFilter>,
    /// Cari berdasarkan nama, username, atau NISN.
    pub q: Option<String>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

/// Query daftar siswa: seperti guru plus filter kelas.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct StudentListQuery {
    pub status: Option<AccountFilter>,
    /// Batasi ke satu kelas.
    pub class_id: Option<uuid::Uuid>,
    pub q: Option<String>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

/// Informasi halaman untuk teks "Menampilkan x dari y".
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub struct PageMeta {
    /// Halaman yang dikembalikan, mulai dari 1.
    #[schema(example = 1)]
    pub page: u32,
    #[schema(example = 20)]
    pub per_page: u32,
    /// Total baris yang cocok dengan filter.
    #[schema(example = 42)]
    pub total: i64,
}

/// Normalises paging input: page >= 1, per_page in 1..=MAX_PER_PAGE.
pub fn paging(page: Option<u32>, per_page: Option<u32>) -> (u32, u32) {
    let page = page.unwrap_or(1).max(1);
    let per_page = per_page.unwrap_or(DEFAULT_PER_PAGE).clamp(1, MAX_PER_PAGE);
    (page, per_page)
}

/// Trims the search term; empty means no filter.
pub fn search_term(q: Option<String>) -> Option<String> {
    q.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}
