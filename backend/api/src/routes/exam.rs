//! DTOs shared by every screen that shows questions the way a student sees
//! them: the teacher preview (S3, FR-15) and the exam itself (S5). They are
//! separate structs by design (CLAUDE.md): `is_correct` has no field here, so
//! it cannot leak through serialisation.

use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

/// Opsi jawaban seperti dilihat siswa: tanpa `is_correct`.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct StudentOption {
    pub id: Uuid,
    /// Teks opsi; `null` bila opsi hanya berupa gambar.
    pub body: Option<String>,
    /// URL bertanda tangan (15 menit) gambar opsi ukuran penuh.
    pub image_url: Option<String>,
}

/// Soal seperti dilihat siswa: tanpa kunci jawaban.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct StudentQuestion {
    pub id: Uuid,
    /// Nomor urut tampilan, mulai dari 1.
    #[schema(example = 1)]
    pub number: u32,
    pub body: String,
    /// URL bertanda tangan gambar soal ukuran penuh (maks 1600 px).
    pub image_url: Option<String>,
    pub options: Vec<StudentOption>,
}
