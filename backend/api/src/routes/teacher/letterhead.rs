//! `GET /teacher/school-letterhead` (S21, FR-109; `docs/TRD.md` 6.17): the
//! school letterhead printed on an exported question sheet. The sheet itself
//! is built in the teacher's browser (ADR-27); this only supplies the fields
//! `/public/branding` does not carry.

use axum::{Json, Router, extract::State, routing::get};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{
    auth::{RequireRole, Teacher},
    error::{ApiError, ErrorBody},
    services,
    state::AppState,
};

/// Kop sekolah untuk naskah soal hasil ekspor. Field yang belum diisi di
/// Profil Sekolah bernilai `null` dan tidak dicetak.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SchoolLetterheadResponse {
    /// Nama sekolah; string kosong sebelum setup selesai.
    #[schema(example = "SMP Nusantara 1")]
    pub name: String,
    #[schema(example = "20212345")]
    pub npsn: Option<String>,
    #[schema(example = "Jl. Raya 12, Cianjur")]
    pub address: Option<String>,
    #[schema(example = "0263 321456")]
    pub phone: Option<String>,
    /// Logo 512 px (WebP) dari `/public/images/{key}`; `null` bila belum ada.
    pub logo_url: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/teacher/school-letterhead", get(school_letterhead))
}

#[utoipa::path(
    get,
    operation_id = "teacher_school_letterhead",
    path = "/teacher/school-letterhead",
    tag = "teacher",
    responses(
        (status = 200, description = "Data kop sekolah untuk ekspor soal", body = SchoolLetterheadResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN", body = ErrorBody),
    )
)]
pub async fn school_letterhead(
    State(state): State<AppState>,
    _user: RequireRole<Teacher>,
) -> Result<Json<SchoolLetterheadResponse>, ApiError> {
    Ok(Json(services::branding::letterhead(&state).await?))
}
