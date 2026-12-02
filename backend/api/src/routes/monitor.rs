//! `/monitor/*`: read-only exam monitoring for proctors and teachers (S11,
//! ADR-15, FR-55–FR-58, FR-64). `RequireRole<Monitor>` refuses super admins
//! and students. There is no ownership check and no write endpoint.
//!
//! The DTOs below are separate structs that have no score, correct count,
//! NISN, answer key, or answers at all (FR-57, `docs/TRD.md` 9 leak tests).

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderName, HeaderValue},
    response::{IntoResponse, Response, sse::Sse},
    routing::get,
};
use boemi_domain::{
    exam::ViolationKind,
    grading::SubmitReason,
    monitor::{MonitorEventCause, MonitorRoomStatus, MonitorStatus},
    rooms::RoomStatus,
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    auth::{Monitor, RequireRole},
    error::{ApiError, ErrorBody},
    routes::teacher::RoomClass,
    services,
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/monitor/rooms/{code}", get(room))
        .route("/monitor/snapshot", get(snapshot))
}

/// Path of the live stream; mounted by `build_router` **outside** the global
/// `TimeoutLayer` and `CompressionLayer` (`docs/TRD.md` 6.11 Infrastruktur).
pub const EVENTS_PATH: &str = "/monitor/events";

/// The SSE route alone (S13) at its full `/api/v1` path, see [`EVENTS_PATH`].
pub fn events_router() -> Router<AppState> {
    Router::new().route(&format!("{}{EVENTS_PATH}", crate::API_PREFIX), get(events))
}

/// Room yang baru ditambahkan ke daftar "Room yang diawasi" (FR-55).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct MonitorRoomInfo {
    #[schema(example = "K7MP2Q")]
    pub code: String,
    #[schema(example = "UH 1: Pecahan")]
    pub title: String,
    #[schema(example = "Matematika")]
    pub subject_name: String,
    #[schema(example = "Bu Sari")]
    pub teacher_name: String,
    /// Kelas sasaran (boleh kosong, ADR-06).
    pub target_classes: Vec<RoomClass>,
    /// Selalu `active`: room lain dijawab `404 ROOM_UNAVAILABLE`.
    pub status: RoomStatus,
    /// `true` bila room milik guru yang meminta ("Room milikmu", S12).
    pub own: bool,
}

/// Satu Room ID di daftar pemantau.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct MonitorRoom {
    #[schema(example = "K7MP2Q")]
    pub code: String,
    /// `null` untuk `unavailable` (judul room Draf/tidak ada tidak dibuka).
    pub title: Option<String>,
    pub status: MonitorRoomStatus,
    /// Hanya untuk `closed` ("Ditutup guru {jam}").
    #[serde(with = "time::serde::rfc3339::option")]
    pub closed_at: Option<OffsetDateTime>,
    /// Siswa yang sudah membuka attempt ("{n} siswa sudah masuk"); 0 untuk
    /// `unavailable`.
    pub entered_count: i64,
}

/// Satu siswa di tabel pemantauan (FR-56). Tanpa nilai, jumlah benar, NISN,
/// soal, atau jawaban (FR-57).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct MonitorParticipant {
    pub student_id: Uuid,
    #[schema(example = "Ani Lestari")]
    pub full_name: String,
    /// Kelas saat mengerjakan, atau kelas saat ini bila belum mulai.
    #[schema(example = "8A")]
    pub class_name: Option<String>,
    #[schema(example = "K7MP2Q")]
    pub room_code: String,
    pub status: MonitorStatus,
    #[serde(with = "time::serde::rfc3339::option")]
    pub started_at: Option<OffsetDateTime>,
    /// Sisa waktu dihitung klien dari `deadline_at` + `server_now` (6.8).
    #[serde(with = "time::serde::rfc3339::option")]
    pub deadline_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub submitted_at: Option<OffsetDateTime>,
    /// Hanya untuk `submitted`.
    pub submit_reason: Option<SubmitReason>,
    /// Total pelanggaran mode fokus yang dihitung (`tab_hidden`,
    /// `window_blur`); tidak direset amnesti. Bunyi peringatan mengikuti
    /// kenaikan angka ini.
    pub violation_count: i32,
    /// Hitungan menuju batas room (total dikurangi amnesti).
    #[schema(example = 1)]
    pub active_violation_count: u32,
    /// Batas pelanggaran fokus room (ADR-19).
    #[schema(example = 2)]
    pub max_focus_violations: u32,
    /// Berapa kali guru memberi amnesti ke siswa ini.
    #[schema(example = 0)]
    pub amnesty_count: u32,
    /// Jenis pelanggaran terakhir yang dihitung.
    pub last_violation_kind: Option<ViolationKind>,
    /// Jam kejadian pelanggaran terakhir (jam server).
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_violation_at: Option<OffsetDateTime>,
    /// Catatan menutup/memuat ulang halaman; bukan pelanggaran.
    pub page_closed_count: i64,
    /// "Perlu ditegur": sedang mengerjakan dengan pelanggaran aktif (FR-58, FR-74).
    pub needs_attention: bool,
    /// "Kesempatan terakhir": satu pelanggaran lagi mengirim jawaban (FR-74).
    pub last_chance: bool,
}

/// Snapshot gabungan semua room di daftar pemantau, dipolling tiap 10 detik.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct MonitorSnapshot {
    #[serde(with = "time::serde::rfc3339")]
    pub server_now: OffsetDateTime,
    /// Satu entri per kode yang diminta, urutan sama dengan `codes`.
    pub rooms: Vec<MonitorRoom>,
    /// Peserta room `active` dan `closed`, urut sesuai 6.11 (FR-58).
    pub items: Vec<MonitorParticipant>,
}

/// Data of SSE `event: participant` (S13): the newest row of one student,
/// sent after the change commits (`docs/TRD.md` 6.11). The client upserts it
/// by (`room_code`, `student_id`).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct MonitorParticipantEvent {
    pub cause: MonitorEventCause,
    /// Server clock when the row was read (6.8).
    #[serde(with = "time::serde::rfc3339")]
    pub server_now: OffsetDateTime,
    pub item: MonitorParticipant,
}

/// Data of SSE `event: room_closed` (S13): the client reloads the snapshot
/// for this room once, then stops updating it (FR-64).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct MonitorRoomClosedEvent {
    #[schema(example = "K7MP2Q")]
    pub code: String,
    #[serde(with = "time::serde::rfc3339")]
    pub closed_at: OffsetDateTime,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SnapshotQuery {
    /// Room ID dipisah koma, maks `MONITOR_MAX_ROOMS` (10).
    #[param(example = "K7MP2Q,R4TW9B")]
    #[serde(default)]
    pub codes: String,
}

#[utoipa::path(
    get,
    operation_id = "monitor_room_show",
    path = "/monitor/rooms/{code}",
    tag = "monitor",
    params(("code" = String, Path, description = "Room ID 6 karakter, tidak peka huruf besar")),
    responses(
        (status = 200, description = "Room Aktif: boleh ditambahkan ke daftar pemantau (FR-55); audit `room.monitor_opened` maks sekali per 30 menit per pengguna per room", body = MonitorRoomInfo),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN: super admin dan siswa", body = ErrorBody),
        (status = 404, description = "ROOM_UNAVAILABLE: tidak ada, Draf, Ditutup, atau kode salah bentuk (jawaban identik)", body = ErrorBody),
        (status = 429, description = "RATE_LIMITED: lebih dari 20 kali per menit", body = ErrorBody),
    )
)]
pub async fn room(
    State(state): State<AppState>,
    user: RequireRole<Monitor>,
    Path(code): Path<String>,
) -> Result<Json<MonitorRoomInfo>, ApiError> {
    Ok(Json(services::monitor::room(&state, &user, &code).await?))
}

#[utoipa::path(
    get,
    operation_id = "monitor_snapshot",
    path = "/monitor/snapshot",
    tag = "monitor",
    params(SnapshotQuery),
    responses(
        (status = 200, description = "Snapshot semua room di daftar: `active`, `closed` (≤ 24 jam, data terakhir, FR-64), atau `unavailable`", body = MonitorSnapshot),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN: super admin dan siswa", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR field `codes`: lebih dari 10 Room ID", body = ErrorBody),
    )
)]
pub async fn snapshot(
    State(state): State<AppState>,
    _user: RequireRole<Monitor>,
    Query(query): Query<SnapshotQuery>,
) -> Result<Json<MonitorSnapshot>, ApiError> {
    Ok(Json(
        services::monitor::snapshot(&state, &query.codes).await?,
    ))
}

#[utoipa::path(
    get,
    operation_id = "monitor_events",
    path = "/monitor/events",
    tag = "monitor",
    params(SnapshotQuery),
    responses(
        (status = 200, description = "Stream SSE (`text/event-stream`, S13, FR-59). Urutan: `event: snapshot` (data `MonitorSnapshot`, juga dikirim ulang bila stream tertinggal), lalu `event: participant` (data `MonitorParticipantEvent`) dan `event: room_closed` (data `MonitorRoomClosedEvent`). Komentar `: ping` tiap 20 detik; sesi divalidasi ulang saat itu dan stream ditutup bila logout atau akun dinonaktifkan. Autosave tidak memancarkan event.", content_type = "text/event-stream", body = MonitorSnapshot),
        (status = 401, description = "UNAUTHENTICATED", body = ErrorBody),
        (status = 403, description = "FORBIDDEN: super admin dan siswa", body = ErrorBody),
        (status = 422, description = "VALIDATION_ERROR field `codes`: lebih dari 10 Room ID", body = ErrorBody),
        (status = 429, description = "RATE_LIMITED: `MONITOR_MAX_STREAMS` stream sudah terbuka; klien memakai polling `GET /monitor/snapshot` 10 detik", body = ErrorBody),
    )
)]
pub async fn events(
    State(state): State<AppState>,
    user: RequireRole<Monitor>,
    Query(query): Query<SnapshotQuery>,
) -> Result<Response, ApiError> {
    let stream = services::monitor::open_stream(&state, user.token_hash, &query.codes).await?;
    let mut response = Sse::new(stream).into_response();
    // Reverse proxies (nginx in front of Caddy at some schools) must not
    // buffer the stream; Caddy flushes `/api/*` immediately (Caddyfile).
    response.headers_mut().insert(
        HeaderName::from_static("x-accel-buffering"),
        HeaderValue::from_static("no"),
    );
    Ok(response)
}
