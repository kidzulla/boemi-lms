//! `/student/*` (S5, FR-16–FR-27): the exam as the student takes it. Every
//! handler is `RequireRole<Student>`; room validity, ownership and the
//! never-leak rules live in `services::exam`. Scores never appear here
//! (FR-30): `ExamSubmitResponse` and `ExamStateResponse` have no score field.
//! S7 adds the history (FR-31, FR-36–FR-38): a score exists only inside
//! `HistoryScored`, the variant `services::history` builds for `closed` rooms.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, post, put},
};
use boemi_domain::{
    exam::{HistoryStatus, ViolationKind},
    grading::SubmitReason,
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::{exam::StudentQuestion, teacher::RoomSubject};
use crate::{
    auth::{RequireRole, Student},
    error::{ApiError, ErrorBody},
    services,
    state::AppState,
};

/// Header carrying the attempt session issued by `POST …/attempt`
/// (`docs/TRD.md` 5). A missing or stale value is `409 SESSION_TAKEN_OVER` (S6).
pub const ATTEMPT_SESSION_HEADER: &str = "x-attempt-session";

/// Halaman info room (FR-21) sebelum siswa menekan Mulai.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ExamRoomInfo {
    #[schema(example = "AB7XY2")]
    pub code: String,
    #[schema(example = "Ulangan Harian 1")]
    pub title: String,
    pub subject: RoomSubject,
    #[schema(example = "Bu Sari")]
    pub teacher_name: String,
    /// Pembukaan dari guru, tampil sebelum Mulai; `null` bila tidak diisi.
    pub opening_text: Option<String>,
    #[schema(example = 20)]
    pub question_count: u32,
    #[schema(example = 60)]
    pub duration_minutes: u32,
    /// Siswa ini sudah mulai dan belum mengirim: tombol menjadi "Lanjutkan".
    pub attempt_in_progress: bool,
    /// Batas pelanggaran fokus room ini (ADR-19): pelanggaran ke-N mengirim jawaban.
    #[schema(example = 2)]
    pub max_focus_violations: u32,
    /// Batas waktu attempt yang sedang berjalan (jam server); `null` bila belum mulai.
    #[serde(with = "time::serde::rfc3339::option")]
    pub deadline_at: Option<OffsetDateTime>,
    /// Jam server saat respons dibuat (FR-24).
    #[serde(with = "time::serde::rfc3339")]
    pub server_now: OffsetDateTime,
}

/// Jawaban yang sudah tersimpan di server, dikirim saat lanjut (PRD 8.2).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ExamSavedAnswer {
    pub question_id: Uuid,
    pub option_id: Uuid,
    #[schema(example = 7)]
    pub client_seq: i64,
}

/// Mulai atau lanjutkan ujian (`docs/TRD.md` 6.2): soal dalam urutan siswa,
/// jawaban tersimpan, batas waktu, dan jam server. Tidak pernah memuat kunci.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ExamAttemptResponse {
    pub attempt_id: Uuid,
    /// Sesi aktif attempt ini; kirim sebagai header `X-Attempt-Session`.
    pub session_id: Uuid,
    pub room: ExamRoomInfo,
    #[serde(with = "time::serde::rfc3339")]
    pub started_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub deadline_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub server_now: OffsetDateTime,
    /// URL gambar bertanda tangan kedaluwarsa setelah ini; panggil ulang
    /// `POST …/attempt` sebelum itu pada ujian panjang.
    #[serde(with = "time::serde::rfc3339")]
    pub image_urls_expire_at: OffsetDateTime,
    pub questions: Vec<StudentQuestion>,
    pub answers: Vec<ExamSavedAnswer>,
    /// Total pelanggaran fokus yang sudah dihitung server (S6). Klien S15
    /// memakai `active_violation_count`.
    #[schema(example = 0)]
    pub violation_count: u32,
    /// Hitungan menuju `room.max_focus_violations` (total dikurangi amnesti).
    #[schema(example = 0)]
    pub active_violation_count: u32,
    /// Berapa kali guru memberi amnesti; klien menampilkan pemberitahuan
    /// sekali saat angka ini naik.
    #[schema(example = 0)]
    pub amnesty_count: u32,
    /// Ambang kehilangan fokus (ms) dari `FOCUS_BLUR_THRESHOLD_MS`; di bawah ini tidak dilaporkan.
    #[schema(example = 2000)]
    pub focus_blur_threshold_ms: u64,
}

/// Autosave satu jawaban (`docs/TRD.md` 6.3).
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ExamSaveAnswerRequest {
    pub option_id: Uuid,
    /// Naik terus di klien; jawaban dengan `client_seq` lebih kecil dari yang tersimpan diabaikan.
    #[schema(example = 7, minimum = 1)]
    pub client_seq: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ExamSaveAnswerResponse {
    pub question_id: Uuid,
    /// Opsi yang kini tersimpan (bisa berbeda dari request bila `applied = false`).
    pub option_id: Uuid,
    pub client_seq: i64,
    /// `false` bila server sudah menyimpan `client_seq` yang lebih besar.
    pub applied: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub server_now: OffsetDateTime,
}

/// Hasil Kirim Jawaban (FR-25, FR-27). Nilai baru tampil setelah room ditutup (FR-30).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ExamSubmitResponse {
    pub attempt_id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub submitted_at: OffsetDateTime,
    pub submit_reason: SubmitReason,
    #[schema(example = 18)]
    pub answered_count: u32,
    #[schema(example = 20)]
    pub total_questions: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExamAttemptStatus {
    InProgress,
    Submitted,
}

/// Status attempt untuk sinkron timer tiap 60 detik (`docs/TRD.md` 6.8).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ExamStateResponse {
    pub attempt_id: Uuid,
    pub status: ExamAttemptStatus,
    #[serde(with = "time::serde::rfc3339")]
    pub server_now: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub deadline_at: OffsetDateTime,
    /// Terisi hanya bila `status = submitted`.
    pub submit_reason: Option<SubmitReason>,
    pub answered_count: u32,
    pub total_questions: u32,
    /// Total pelanggaran fokus yang sudah dihitung server (S6).
    pub violation_count: u32,
    /// Hitungan menuju batas room (total dikurangi amnesti).
    pub active_violation_count: u32,
    /// Batas pelanggaran fokus room saat ini; guru bisa menaikkannya di
    /// tengah ujian (FR-69).
    pub max_focus_violations: u32,
    /// Naik setiap guru memberi amnesti (FR-70).
    pub amnesty_count: u32,
}

/// Laporan pelanggaran mode fokus (`docs/TRD.md` 6.4, PRD 8.1). Server yang
/// menghitung; `occurred_at`/`duration_ms` dari klien hanya catatan.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ExamViolationRequest {
    pub kind: ViolationKind,
    /// Waktu kejadian menurut jam perangkat (catatan audit saja).
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub occurred_at: Option<OffsetDateTime>,
    /// Lama kehilangan fokus (ms), bila diketahui.
    #[schema(example = 3200)]
    pub duration_ms: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ViolationOutcome {
    /// Di bawah batas room: tampilkan `FocusWarning`, timer tetap berjalan.
    Warning,
    /// Mencapai batas room: attempt dikirim dengan `focus_violation`.
    Submitted,
    /// `page_closed`: hanya dicatat untuk rekap guru, tidak dihitung.
    Recorded,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ExamViolationResponse {
    pub attempt_id: Uuid,
    pub kind: ViolationKind,
    /// Total pelanggaran yang sudah dihitung setelah laporan ini.
    pub violation_count: u32,
    /// Hitungan menuju batas room setelah laporan ini.
    pub active_violation_count: u32,
    /// Batas pelanggaran fokus room saat laporan ini dihitung.
    pub max_focus_violations: u32,
    pub outcome: ViolationOutcome,
    /// Terisi hanya bila `outcome = submitted`.
    pub submit_reason: Option<SubmitReason>,
    #[serde(with = "time::serde::rfc3339")]
    pub server_now: OffsetDateTime,
}

// ---------- S7: riwayat & nilai ----------

/// Filter riwayat (FR-37): kosong = semua.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct HistoryQuery {
    /// `waiting_result`, `score_available`, atau `not_taken`.
    pub status: Option<HistoryStatus>,
}

/// Menunggu hasil: room belum Ditutup. Sengaja tidak punya field nilai
/// apa pun (FR-30); `in_progress = true` berarti attempt masih bisa dilanjutkan.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct HistoryWaiting {
    #[serde(with = "time::serde::rfc3339")]
    pub started_at: OffsetDateTime,
    /// `null` selama attempt masih berjalan.
    #[serde(with = "time::serde::rfc3339::option")]
    pub submitted_at: Option<OffsetDateTime>,
    pub in_progress: bool,
}

/// Nilai tersedia: room sudah Ditutup (FR-38). Tanpa kunci jawaban.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct HistoryScored {
    /// 0–100, dibulatkan (FR-28).
    #[schema(example = 80)]
    pub score: u8,
    #[schema(example = 8)]
    pub correct_count: u32,
    #[schema(example = 10)]
    pub total_questions: u32,
    #[serde(with = "time::serde::rfc3339")]
    pub started_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub submitted_at: OffsetDateTime,
    pub submit_reason: SubmitReason,
}

/// Hasil per room, dibedakan `status` (`docs/TRD.md` 13.2). Nilai hanya ada
/// di `score_available`; `waiting_result` dan `not_taken` adalah struct lain.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum HistoryResult {
    WaitingResult(HistoryWaiting),
    ScoreAvailable(HistoryScored),
    /// Room Ditutup untuk kelas siswa, tanpa attempt (FR-36: tanggal dan nilai "–").
    NotTaken,
}

/// Satu baris Riwayat Ujian (FR-36).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct StudentHistoryItem {
    pub room_id: Uuid,
    /// Room ID; room Ditutup tetap dijawab `ROOM_UNAVAILABLE`, jadi hanya untuk tombol Lanjutkan.
    #[schema(example = "AB7XY2")]
    pub code: String,
    #[schema(example = "Ulangan Harian 1")]
    pub title: String,
    pub subject: RoomSubject,
    #[schema(example = "Bu Sari")]
    pub teacher_name: String,
    #[serde(with = "time::serde::rfc3339::option")]
    pub closed_at: Option<OffsetDateTime>,
    pub result: HistoryResult,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct StudentHistoryResponse {
    /// Terbaru di atas (FR-31).
    pub items: Vec<StudentHistoryItem>,
    #[serde(with = "time::serde::rfc3339")]
    pub server_now: OffsetDateTime,
}

/// Detail hasil (`/siswa/riwayat/:roomId`, FR-38).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct StudentHistoryDetail {
    pub room_id: Uuid,
    #[schema(example = "AB7XY2")]
    pub code: String,
    #[schema(example = "Ulangan Harian 1")]
    pub title: String,
    pub subject: RoomSubject,
    #[schema(example = "Bu Sari")]
    pub teacher_name: String,
    #[schema(example = 10)]
    pub question_count: u32,
    #[schema(example = 60)]
    pub duration_minutes: u32,
    #[serde(with = "time::serde::rfc3339::option")]
    pub closed_at: Option<OffsetDateTime>,
    pub result: HistoryResult,
    #[serde(with = "time::serde::rfc3339")]
    pub server_now: OffsetDateTime,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/student/rooms/{code}", get(room_info))
        .route("/student/rooms/{code}/attempt", post(start_attempt))
        .route("/student/attempts/{id}/answers/{qid}", put(save_answer))
        .route("/student/attempts/{id}/submit", post(submit_attempt))
        .route("/student/attempts/{id}/state", get(attempt_state))
        .route("/student/attempts/{id}/violations", post(report_violation))
        .route("/student/history", get(history_list))
        .route("/student/history/{room_id}", get(history_detail))
}

fn attempt_session(headers: &HeaderMap) -> Option<Uuid> {
    headers
        .get(ATTEMPT_SESSION_HEADER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
}

#[utoipa::path(
    get,
    operation_id = "student_rooms_show",
    path = "/student/rooms/{code}",
    tag = "student",
    params(("code" = String, Path, description = "Room ID 6 karakter, tidak peka huruf besar")),
    responses(
        (status = 200, description = "Room Aktif: info untuk halaman sebelum Mulai (FR-21)", body = ExamRoomInfo),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN", body = ErrorBody),
        (status = 404, description = "ROOM_UNAVAILABLE: room tidak ada, belum aktif, atau ditutup (jawaban identik, FR-19)", body = ErrorBody),
        (status = 409, description = "ALREADY_SUBMITTED: siswa sudah mengerjakan room ini (FR-20)", body = ErrorBody),
        (status = 429, description = "RATE_LIMITED: lebih dari 20 kali per menit", body = ErrorBody),
    )
)]
pub async fn room_info(
    State(state): State<AppState>,
    user: RequireRole<Student>,
    Path(code): Path<String>,
) -> Result<Json<ExamRoomInfo>, ApiError> {
    Ok(Json(services::exam::room_info(&state, &user, &code).await?))
}

#[utoipa::path(
    post,
    operation_id = "student_attempt_start",
    path = "/student/rooms/{code}/attempt",
    tag = "student",
    params(("code" = String, Path)),
    responses(
        (status = 200, description = "Mulai (attempt baru, `deadline_at` dari jam server, urutan diacak bila room mengaktifkannya) atau lanjutkan (urutan & jawaban tersimpan); `session_id` baru tiap panggilan mengambil alih sesi lama (SESSION_TAKEN_OVER di tab lain); `violation_count` ikut supaya peringatan ke-1 tampil saat lanjut", body = ExamAttemptResponse),
        (status = 404, description = "ROOM_UNAVAILABLE", body = ErrorBody),
        (status = 409, description = "ALREADY_SUBMITTED: sudah pernah mengirim, termasuk bila waktunya habis", body = ErrorBody),
        (status = 429, description = "RATE_LIMITED", body = ErrorBody),
    )
)]
pub async fn start_attempt(
    State(state): State<AppState>,
    user: RequireRole<Student>,
    Path(code): Path<String>,
) -> Result<Json<ExamAttemptResponse>, ApiError> {
    Ok(Json(services::exam::start(&state, &user, &code).await?))
}

#[utoipa::path(
    put,
    operation_id = "student_answer_save",
    path = "/student/attempts/{id}/answers/{qid}",
    tag = "student",
    params(
        ("id" = Uuid, Path, description = "Attempt milik siswa ini"),
        ("qid" = Uuid, Path, description = "Soal di attempt itu"),
        ("X-Attempt-Session" = Option<Uuid>, Header, description = "`session_id` dari POST …/attempt"),
    ),
    request_body = ExamSaveAnswerRequest,
    responses(
        (status = 200, description = "Tersimpan (`applied = true`) atau diabaikan karena sudah ada `client_seq` lebih besar (`applied = false`)", body = ExamSaveAnswerResponse),
        (status = 403, description = "FORBIDDEN: attempt siswa lain", body = ErrorBody),
        (status = 404, description = "NOT_FOUND: attempt tidak ada", body = ErrorBody),
        (status = 409, description = "ATTEMPT_SUBMITTED dengan `submit_reason`; juga bila `deadline_at` + toleransi sudah lewat (dikirim otomatis `time_up`). SESSION_TAKEN_OVER bila header bukan sesi aktif terbaru", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR: `option_id` bukan opsi soal ini / `client_seq` < 1", body = ErrorBody),
        (status = 429, description = "RATE_LIMITED: lebih dari 5 kali per detik", body = ErrorBody),
    )
)]
pub async fn save_answer(
    State(state): State<AppState>,
    user: RequireRole<Student>,
    Path((id, qid)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
    Json(body): Json<ExamSaveAnswerRequest>,
) -> Result<Json<ExamSaveAnswerResponse>, ApiError> {
    let session = attempt_session(&headers);
    Ok(Json(
        services::exam::save_answer(&state, &user, id, qid, session, body).await?,
    ))
}

#[utoipa::path(
    post,
    operation_id = "student_attempt_submit",
    path = "/student/attempts/{id}/submit",
    tag = "student",
    params(
        ("id" = Uuid, Path),
        ("X-Attempt-Session" = Option<Uuid>, Header),
    ),
    responses(
        (status = 200, description = "Dikirim lewat `finalize_attempt` (manual; `time_up` bila batas waktu + toleransi sudah lewat). Tanpa nilai (FR-30)", body = ExamSubmitResponse),
        (status = 403, description = "FORBIDDEN", body = ErrorBody),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 409, description = "ATTEMPT_SUBMITTED dengan `submit_reason`: sudah terkirim sebelumnya; SESSION_TAKEN_OVER bila header bukan sesi aktif terbaru", body = ErrorBody),
    )
)]
pub async fn submit_attempt(
    State(state): State<AppState>,
    user: RequireRole<Student>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<ExamSubmitResponse>, ApiError> {
    let session = attempt_session(&headers);
    Ok(Json(
        services::exam::submit(&state, &user, id, session).await?,
    ))
}

#[utoipa::path(
    get,
    operation_id = "student_attempt_state",
    path = "/student/attempts/{id}/state",
    tag = "student",
    params(
        ("id" = Uuid, Path),
        ("X-Attempt-Session" = Option<Uuid>, Header),
    ),
    responses(
        (status = 200, description = "Masih berjalan atau sudah terkirim (dengan `submit_reason`); `deadline_at` lewat → dikirim otomatis `time_up`. Tanpa nilai", body = ExamStateResponse),
        (status = 403, description = "FORBIDDEN", body = ErrorBody),
        (status = 404, description = "NOT_FOUND", body = ErrorBody),
        (status = 409, description = "SESSION_TAKEN_OVER: header bukan sesi aktif terbaru (ujian dibuka di tempat lain)", body = ErrorBody),
    )
)]
pub async fn attempt_state(
    State(state): State<AppState>,
    user: RequireRole<Student>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<ExamStateResponse>, ApiError> {
    let session = attempt_session(&headers);
    Ok(Json(
        services::exam::state(&state, &user, id, session).await?,
    ))
}

#[utoipa::path(
    post,
    operation_id = "student_violation_report",
    path = "/student/attempts/{id}/violations",
    tag = "student",
    params(
        ("id" = Uuid, Path),
        ("X-Attempt-Session" = Option<Uuid>, Header, description = "`session_id` dari POST …/attempt"),
    ),
    request_body = ExamViolationRequest,
    responses(
        (status = 200, description = "`tab_hidden`/`window_blur`: dicatat dan dihitung di transaksi terkunci; di bawah batas room → `warning`, mencapai batas → `submitted` (`finalize_attempt(focus_violation)`). `page_closed`: `recorded` saja untuk rekap guru, tidak dihitung (keputusan PM S6)", body = ExamViolationResponse),
        (status = 403, description = "FORBIDDEN: attempt siswa lain", body = ErrorBody),
        (status = 404, description = "NOT_FOUND: attempt tidak ada", body = ErrorBody),
        (status = 409, description = "ATTEMPT_SUBMITTED dengan `submit_reason` (termasuk `time_up` bila batas waktu + toleransi lewat); SESSION_TAKEN_OVER bila header bukan sesi aktif terbaru", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR: `kind` tidak dikenal", body = ErrorBody),
    )
)]
pub async fn report_violation(
    State(state): State<AppState>,
    user: RequireRole<Student>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(body): Json<ExamViolationRequest>,
) -> Result<Json<ExamViolationResponse>, ApiError> {
    let session = attempt_session(&headers);
    Ok(Json(
        services::exam::report_violation(&state, &user, id, session, body).await?,
    ))
}

#[utoipa::path(
    get,
    operation_id = "student_history_list",
    path = "/student/history",
    tag = "student",
    params(HistoryQuery),
    responses(
        (status = 200, description = "Riwayat ujian siswa ini (FR-31): room yang pernah dikerjakan (Menunggu hasil sampai room Ditutup, lalu Nilai tersedia) ditambah room Ditutup untuk kelasnya yang tidak dikerjakan (Tidak mengerjakan). Terbaru di atas; nilai hanya ada pada `score_available` (FR-30)", body = StudentHistoryResponse),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN", body = ErrorBody),
    )
)]
pub async fn history_list(
    State(state): State<AppState>,
    user: RequireRole<Student>,
    Query(query): Query<HistoryQuery>,
) -> Result<Json<StudentHistoryResponse>, ApiError> {
    Ok(Json(
        services::history::list(&state, &user, query.status).await?,
    ))
}

#[utoipa::path(
    get,
    operation_id = "student_history_detail",
    path = "/student/history/{room_id}",
    tag = "student",
    params(("room_id" = Uuid, Path, description = "Room dari daftar riwayat")),
    responses(
        (status = 200, description = "Detail hasil (FR-38): nilai, benar dari total, waktu mulai & kirim, cara submit — hanya bila room Ditutup; sebelumnya `waiting_result` tanpa nilai. Tanpa kunci jawaban", body = StudentHistoryDetail),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN", body = ErrorBody),
        (status = 404, description = "NOT_FOUND: room bukan bagian riwayat siswa ini (termasuk attempt siswa lain)", body = ErrorBody),
    )
)]
pub async fn history_detail(
    State(state): State<AppState>,
    user: RequireRole<Student>,
    Path(room_id): Path<Uuid>,
) -> Result<Json<StudentHistoryDetail>, ApiError> {
    Ok(Json(
        services::history::detail(&state, &user, room_id).await?,
    ))
}
