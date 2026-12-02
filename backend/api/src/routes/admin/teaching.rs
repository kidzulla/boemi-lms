//! `/admin/teaching-assignments` (FR-42): guru pengampu per mapel × kelas.

use axum::{
    Json, Router,
    extract::{Query, State},
    routing::get,
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    auth::{RequireRole, SuperAdmin},
    error::{ApiError, ErrorBody},
    services,
    state::AppState,
};

#[derive(Debug, Clone, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TeachingQuery {
    /// Mapel yang pengampunya ditampilkan.
    pub subject_id: Uuid,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SubjectRef {
    pub id: Uuid,
    #[schema(example = "Matematika")]
    pub name: String,
}

/// Pilihan guru untuk select: hanya guru aktif.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TeacherOption {
    pub id: Uuid,
    #[schema(example = "Budi Santoso")]
    pub full_name: String,
    #[schema(example = "budi.santoso")]
    pub username: String,
}

/// Pengampu satu kelas untuk mapel terpilih; `teacher_ids` kosong = belum ada pengampu.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ClassAssignment {
    pub class_id: Uuid,
    #[schema(example = "7A")]
    pub class_name: String,
    #[schema(example = "2026/2027")]
    pub academic_year: String,
    /// Boleh lebih dari satu guru per kelas (PK `teaching_assignments`).
    pub teacher_ids: Vec<Uuid>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TeachingAssignmentsResponse {
    pub subject: SubjectRef,
    /// Satu entri per kelas aktif, urut nama kelas.
    pub classes: Vec<ClassAssignment>,
    pub teachers: Vec<TeacherOption>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct AssignmentInput {
    pub class_id: Uuid,
    pub teacher_ids: Vec<Uuid>,
}

/// Mengganti seluruh pengampu satu mapel; kelas yang tidak disebut menjadi tanpa pengampu.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ReplaceAssignmentsRequest {
    pub subject_id: Uuid,
    pub assignments: Vec<AssignmentInput>,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/admin/teaching-assignments", get(show).put(replace))
}

#[utoipa::path(
    get,
    operation_id = "admin_teaching_show",
    path = "/admin/teaching-assignments",
    tag = "admin",
    params(TeachingQuery),
    responses(
        (status = 200, description = "Pengampu per kelas untuk satu mapel", body = TeachingAssignmentsResponse),
        (status = 404, description = "NOT_FOUND: mapel tidak ada", body = ErrorBody),
    )
)]
pub async fn show(
    State(state): State<AppState>,
    _user: RequireRole<SuperAdmin>,
    Query(query): Query<TeachingQuery>,
) -> Result<Json<TeachingAssignmentsResponse>, ApiError> {
    Ok(Json(
        services::admin::teaching::show(&state, query.subject_id).await?,
    ))
}

#[utoipa::path(
    put,
    operation_id = "admin_teaching_replace",
    path = "/admin/teaching-assignments",
    tag = "admin",
    request_body = ReplaceAssignmentsRequest,
    responses(
        (status = 200, description = "Pengampu disimpan", body = TeachingAssignmentsResponse),
        (status = 404, description = "NOT_FOUND: mapel tidak ada", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR: kelas/guru tidak aktif atau tidak ada", body = ErrorBody),
    )
)]
pub async fn replace(
    State(state): State<AppState>,
    user: RequireRole<SuperAdmin>,
    Json(body): Json<ReplaceAssignmentsRequest>,
) -> Result<Json<TeachingAssignmentsResponse>, ApiError> {
    Ok(Json(
        services::admin::teaching::replace(&state, user.id, body).await?,
    ))
}
