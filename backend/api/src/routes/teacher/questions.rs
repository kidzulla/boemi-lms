//! `/teacher/rooms/{id}/questions*` (FR-11–FR-13). The DTOs here carry
//! `is_correct` and are only ever returned to the owning teacher.

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, patch, post, put},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::{RequireRole, Teacher},
    error::{ApiError, ErrorBody},
    services,
    state::AppState,
};

/// Opsi jawaban beserta kuncinya (hanya untuk guru pemilik room).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct QuestionOptionItem {
    pub id: Uuid,
    /// 1..=5.
    pub position: u32,
    pub body: Option<String>,
    pub image_key: Option<String>,
    /// URL bertanda tangan (15 menit) varian penuh.
    pub image_url: Option<String>,
    /// URL bertanda tangan varian thumbnail 400 px.
    pub thumb_url: Option<String>,
    pub is_correct: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TeacherQuestion {
    pub id: Uuid,
    /// Urutan di room, mulai dari 1.
    pub position: u32,
    pub body: String,
    pub image_key: Option<String>,
    pub image_url: Option<String>,
    pub thumb_url: Option<String>,
    /// 2–5 opsi, tepat satu `is_correct`.
    pub options: Vec<QuestionOptionItem>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct QuestionListResponse {
    pub items: Vec<TeacherQuestion>,
    /// `false` setelah room pernah aktif (FR-07).
    pub questions_editable: bool,
    /// Batas ADR-07 dari konfigurasi.
    pub max_questions: u32,
    pub max_options: u32,
}

/// Opsi dalam request; teks dan/atau gambar (FR-12).
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct OptionInputBody {
    pub body: Option<String>,
    /// Kunci dari `POST /uploads/images`.
    pub image_key: Option<String>,
    #[serde(default)]
    pub is_correct: bool,
}

/// Isi soal untuk tambah (POST) maupun ubah (PATCH, mengganti seluruh isi).
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct QuestionInputBody {
    /// Wajib, maks 2000 karakter.
    #[schema(example = "Hasil dari 3/4 + 1/2 adalah …")]
    pub body: String,
    pub image_key: Option<String>,
    /// 2–5 opsi, tepat satu `is_correct: true`.
    pub options: Vec<OptionInputBody>,
}

/// Urutan baru: setiap id soal room tepat satu kali.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ReorderQuestionsRequest {
    pub question_ids: Vec<Uuid>,
}

/// Simpan banyak soal sekaligus (S18): semuanya tersimpan atau tidak sama sekali.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct BatchQuestionsRequest {
    /// Minimal 1 soal; bentuk dan validasinya sama dengan soal tunggal.
    /// Ditambahkan di akhir urutan room, sesuai urutan di sini.
    pub questions: Vec<QuestionInputBody>,
    /// Permintaan generate asal soal ini (opsional): harus `succeeded`, milik
    /// guru dan room ini, dan belum pernah disimpan.
    pub generation_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct BatchQuestionsResponse {
    /// Soal yang baru disimpan, berurutan.
    pub questions: Vec<TeacherQuestion>,
    /// Jumlah soal room setelah penyimpanan.
    pub question_count: u32,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/teacher/rooms/{id}/questions", get(list).post(create))
        .route("/teacher/rooms/{id}/questions/batch", post(create_batch))
        .route("/teacher/rooms/{id}/questions/order", put(reorder))
        .route(
            "/teacher/rooms/{id}/questions/{qid}",
            patch(update).delete(delete),
        )
}

#[utoipa::path(
    get,
    operation_id = "teacher_questions_list",
    path = "/teacher/rooms/{id}/questions",
    tag = "teacher",
    params(("id" = Uuid, Path)),
    responses(
        (status = 200, body = QuestionListResponse),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path(id): Path<Uuid>,
) -> Result<Json<QuestionListResponse>, ApiError> {
    Ok(Json(services::questions::list(&state, user.id, id).await?))
}

#[utoipa::path(
    post,
    operation_id = "teacher_questions_create",
    path = "/teacher/rooms/{id}/questions",
    tag = "teacher",
    params(("id" = Uuid, Path)),
    request_body = QuestionInputBody,
    responses(
        (status = 201, description = "Soal ditambahkan di posisi terakhir", body = TeacherQuestion),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 409, description = "ROOM_LOCKED", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR: `body`, `options`, `options[i].body`, `options[i].image_key`, `image_key`, atau `questions` (batas 100)", body = ErrorBody),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path(id): Path<Uuid>,
    Json(body): Json<QuestionInputBody>,
) -> Result<(StatusCode, Json<TeacherQuestion>), ApiError> {
    let q = services::questions::create(&state, user.id, id, body).await?;
    Ok((StatusCode::CREATED, Json(q)))
}

#[utoipa::path(
    post,
    operation_id = "teacher_questions_create_batch",
    path = "/teacher/rooms/{id}/questions/batch",
    tag = "teacher",
    params(("id" = Uuid, Path)),
    request_body = BatchQuestionsRequest,
    responses(
        (status = 201, description = "Semua soal ditambahkan di akhir urutan dalam satu transaksi", body = BatchQuestionsResponse),
        (status = 403, description = "FORBIDDEN: room guru lain", body = ErrorBody),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 409, description = "ROOM_LOCKED: room sudah pernah diaktifkan (FR-98)", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR: `questions` (kosong atau melewati batas soal room; tidak ada yang tersimpan), `questions[i].body`, `questions[i].options`, `questions[i].options[j].body`, atau `generation_id`", body = ErrorBody),
    )
)]
pub async fn create_batch(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path(id): Path<Uuid>,
    Json(body): Json<BatchQuestionsRequest>,
) -> Result<(StatusCode, Json<BatchQuestionsResponse>), ApiError> {
    let saved = services::questions::create_batch(&state, user.id, id, body).await?;
    Ok((StatusCode::CREATED, Json(saved)))
}

#[utoipa::path(
    patch,
    operation_id = "teacher_questions_update",
    path = "/teacher/rooms/{id}/questions/{qid}",
    tag = "teacher",
    params(("id" = Uuid, Path), ("qid" = Uuid, Path)),
    request_body = QuestionInputBody,
    responses(
        (status = 200, description = "Isi soal diganti seluruhnya (id opsi baru)", body = TeacherQuestion),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 409, description = "ROOM_LOCKED", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR", body = ErrorBody),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path((id, qid)): Path<(Uuid, Uuid)>,
    Json(body): Json<QuestionInputBody>,
) -> Result<Json<TeacherQuestion>, ApiError> {
    Ok(Json(
        services::questions::update(&state, user.id, id, qid, body).await?,
    ))
}

#[utoipa::path(
    delete,
    operation_id = "teacher_questions_delete",
    path = "/teacher/rooms/{id}/questions/{qid}",
    tag = "teacher",
    params(("id" = Uuid, Path), ("qid" = Uuid, Path)),
    responses(
        (status = 204, description = "Soal dihapus, posisi soal lain dirapatkan"),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 409, description = "ROOM_LOCKED", body = ErrorBody),
    )
)]
pub async fn delete(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path((id, qid)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    services::questions::delete(&state, user.id, id, qid).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    put,
    operation_id = "teacher_questions_reorder",
    path = "/teacher/rooms/{id}/questions/order",
    tag = "teacher",
    params(("id" = Uuid, Path)),
    request_body = ReorderQuestionsRequest,
    responses(
        (status = 200, description = "Urutan baru", body = QuestionListResponse),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 409, description = "ROOM_LOCKED", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR field `question_ids`", body = ErrorBody),
    )
)]
pub async fn reorder(
    State(state): State<AppState>,
    user: RequireRole<Teacher>,
    Path(id): Path<Uuid>,
    Json(body): Json<ReorderQuestionsRequest>,
) -> Result<Json<QuestionListResponse>, ApiError> {
    Ok(Json(
        services::questions::reorder(&state, user.id, id, body).await?,
    ))
}
