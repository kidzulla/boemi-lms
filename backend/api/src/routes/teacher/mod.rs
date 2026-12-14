//! Teacher endpoints under `/teacher/*` (`docs/TRD.md` 5; FR-01–FR-15).
//! Every handler takes `RequireRole<Teacher>`; ownership
//! (`rooms.teacher_id = user.id`) is checked in `services::rooms` /
//! `services::questions`, never here.

pub mod ai;
pub mod ai_generations;
pub mod letterhead;
pub mod questions;
pub mod reports;
pub mod rooms;

use axum::Router;
use boemi_domain::rooms::RoomStatus;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{routes::admin::PageMeta, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(rooms::router())
        .merge(questions::router())
        .merge(reports::router())
        .merge(ai::router())
        .merge(ai_generations::router())
        .merge(letterhead::router())
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RoomSubject {
    pub id: Uuid,
    #[schema(example = "Matematika")]
    pub name: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RoomClass {
    pub id: Uuid,
    #[schema(example = "7A")]
    pub name: String,
    #[schema(example = "2026/2027")]
    pub academic_year: String,
}

/// Satu mapel yang diampu guru beserta kelas-kelasnya (dasar pilihan form room).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TeacherAssignment {
    pub subject: RoomSubject,
    pub classes: Vec<RoomClass>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TeacherAssignmentsResponse {
    pub items: Vec<TeacherAssignment>,
}

/// Filter daftar room guru (FR-39).
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct RoomListQuery {
    /// `draft`, `active`, atau `closed`; kosong = semua.
    pub status: Option<RoomStatus>,
    pub subject_id: Option<Uuid>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

/// Progres peserta (FR-39). `expected` hanya ada bila room punya kelas sasaran;
/// `participants` (S8) juga menghitung siswa luar kelas sasaran yang mengerjakan.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RoomProgress {
    /// Siswa yang sudah menekan Mulai.
    pub started: i64,
    /// Siswa yang jawabannya sudah terkirim.
    pub submitted: i64,
    /// Siswa aktif di kelas sasaran; `null` tanpa kelas sasaran (ADR-06).
    pub expected: Option<i64>,
    /// Peserta = siswa aktif di kelas sasaran ∪ siswa yang punya attempt
    /// (ADR-06). Dasar "24 dari 32 sudah mengirim".
    pub participants: i64,
}

/// Room seperti dilihat pemiliknya.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RoomItem {
    pub id: Uuid,
    /// Room ID 6 karakter tanpa O/0/I/1/L (FR-08).
    #[schema(example = "AB7XY2")]
    pub code: String,
    /// Path link room untuk siswa, mis. `/r/AB7XY2` (FR-09).
    #[schema(example = "/r/AB7XY2")]
    pub link: String,
    #[schema(example = "Ulangan Harian 1")]
    pub title: String,
    /// Pembukaan untuk siswa (maks 1.000 karakter); `null` bila tidak diisi.
    #[schema(example = "Baca setiap soal dengan teliti. Selamat mengerjakan.")]
    pub opening_text: Option<String>,
    pub subject: RoomSubject,
    /// Kelas sasaran, opsional dan boleh banyak; tidak membatasi akses (ADR-06).
    pub target_classes: Vec<RoomClass>,
    pub status: RoomStatus,
    #[serde(with = "time::serde::rfc3339::option")]
    pub start_label_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub end_label_at: Option<OffsetDateTime>,
    /// 5–240 (ADR-07).
    #[schema(example = 60)]
    pub duration_minutes: u32,
    pub shuffle_questions: bool,
    pub shuffle_options: bool,
    /// Batas pelanggaran fokus (ADR-19): pelanggaran terhitung yang ke-N
    /// mengirim jawaban siswa. 2–10, bawaan 2.
    #[schema(example = 2, minimum = 2, maximum = 10)]
    pub max_focus_violations: u32,
    pub question_count: u32,
    /// `false` setelah room pernah aktif (FR-07): editor soal terkunci.
    pub questions_editable: bool,
    #[serde(with = "time::serde::rfc3339::option")]
    pub locked_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub activated_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub closed_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
    pub progress: RoomProgress,
    /// Rata-rata nilai 0–100 dari attempt terkirim; `null` bila belum ada.
    /// Hanya untuk guru (FR-34); siswa tetap baru melihat nilai setelah Ditutup.
    pub average_score: Option<f64>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RoomListResponse {
    pub items: Vec<RoomItem>,
    pub meta: PageMeta,
}

/// Buat room Draf (FR-01–FR-04). Mapel harus diampu guru; kelas sasaran harus
/// termasuk kelas yang diampu untuk mapel itu.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateRoomRequest {
    /// Wajib, maks 200 karakter.
    #[schema(example = "Ulangan Harian 1")]
    pub title: String,
    pub subject_id: Uuid,
    /// Pembukaan untuk siswa, tampil sebelum Mulai. Opsional, maks 1.000
    /// karakter; dipangkas, kosong = tidak ada.
    #[serde(default)]
    pub opening_text: Option<String>,
    /// Opsional, boleh lebih dari satu.
    #[serde(default)]
    pub target_class_ids: Vec<Uuid>,
    /// Penanda jadwal saja, tidak membuka room otomatis (FR-02).
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub start_label_at: Option<OffsetDateTime>,
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub end_label_at: Option<OffsetDateTime>,
    /// 5–240 menit (ADR-07).
    #[schema(example = 60)]
    pub duration_minutes: u32,
    #[serde(default)]
    pub shuffle_questions: bool,
    #[serde(default)]
    pub shuffle_options: bool,
    /// Batas pelanggaran fokus, 2–10 (ADR-19); tidak dikirim = 2.
    #[serde(default)]
    #[schema(example = 2, minimum = 2, maximum = 10)]
    pub max_focus_violations: Option<u32>,
}

/// Ubah pengaturan room selama Draf; field yang tidak dikirim tidak berubah.
/// `start_label_at`/`end_label_at`/`opening_text` bernilai `null` menghapus isinya.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
pub struct UpdateRoomRequest {
    pub title: Option<String>,
    /// Pembukaan untuk siswa (maks 1.000 karakter); `null` atau kosong menghapus.
    #[serde(default, with = "double_option_string")]
    #[schema(value_type = Option<String>)]
    pub opening_text: Option<Option<String>>,
    pub subject_id: Option<Uuid>,
    pub target_class_ids: Option<Vec<Uuid>>,
    #[serde(default, with = "double_option_rfc3339")]
    #[schema(value_type = Option<String>, format = DateTime)]
    pub start_label_at: Option<Option<OffsetDateTime>>,
    #[serde(default, with = "double_option_rfc3339")]
    #[schema(value_type = Option<String>, format = DateTime)]
    pub end_label_at: Option<Option<OffsetDateTime>>,
    pub duration_minutes: Option<u32>,
    pub shuffle_questions: Option<bool>,
    pub shuffle_options: Option<bool>,
    /// Batas pelanggaran fokus, 2–10 (ADR-19). Saat room Aktif pakai
    /// `PUT /teacher/rooms/{id}/focus-limit` (hanya boleh naik).
    #[schema(example = 3, minimum = 2, maximum = 10)]
    pub max_focus_violations: Option<u32>,
}

/// `Option<Option<T>>`: absent = keep, `null` = clear, value = set.
mod double_option_rfc3339 {
    use serde::{Deserialize, Deserializer};
    use time::OffsetDateTime;

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<Option<OffsetDateTime>>, D::Error> {
        #[derive(Deserialize)]
        struct Wrap(#[serde(with = "time::serde::rfc3339::option")] Option<OffsetDateTime>);
        Ok(Some(Wrap::deserialize(d)?.0))
    }
}

/// `Option<Option<String>>`: absent = keep, `null` = clear, value = set.
mod double_option_string {
    use serde::{Deserialize, Deserializer};

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<Option<String>>, D::Error> {
        Ok(Some(Option::<String>::deserialize(d)?))
    }
}
