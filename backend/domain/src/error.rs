//! Error catalogue from `docs/TRD.md` 12.1. The HTTP layer maps every
//! [`ErrorCode`] to its status and the frontend maps it to user-facing copy.

use serde::Serialize;
use thiserror::Error;

/// Stable machine-readable error codes exposed to clients as `{ "code": ... }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    Unauthenticated,
    Forbidden,
    ValidationError,
    RoomUnavailable,
    AlreadySubmitted,
    RoomNotReady,
    RoomLocked,
    SessionTakenOver,
    AttemptSubmitted,
    AmnestyNotAllowed,
    RateLimited,
    SetupTokenInvalid,
    SetupAlreadyDone,
    ColorContrastTooLow,
    WeakPassword,
    InUse,
    CannotModifySelf,
    /// Nama kelas/mapel sama dengan item yang diarsipkan; body memuat `archived_id`.
    NameInArchive,
    /// Nonaktifkan guru yang masih punya room Aktif tanpa `close_active_rooms: true`.
    TeacherHasActiveRooms,
    /// Fitur AI belum dikonfigurasi, nonaktif, atau Bermasalah (S16–S18).
    AiDisabled,
    /// Jatah generate harian guru habis; body memuat `resets_at` (S18).
    AiDailyLimitReached,
    /// Batas token bulanan instalasi tercapai (K9); body memuat `resets_at` (S18).
    AiMonthlyLimitReached,
    /// Guru masih punya permintaan generate berjalan (S18).
    AiGenerateInProgress,
    /// Simpan konfigurasi AI tanpa uji koneksi yang cocok (FR-80).
    AiNotVerified,
    /// Uji koneksi gagal; body memuat `reason`.
    AiConnectionFailed,
    /// `AI_SECRET_KEY` kosong di `.env`: uji koneksi dan simpan ditolak.
    AiSecretKeyMissing,
    /// Not in the TRD table: generic "route not found" for unknown paths.
    NotFound,
    /// Not in the TRD table: unexpected server failure; details only in logs.
    InternalError,
}

impl ErrorCode {
    /// HTTP status per `docs/TRD.md` 12.1.
    pub const fn http_status(self) -> u16 {
        match self {
            Self::Unauthenticated => 401,
            Self::Forbidden | Self::SetupTokenInvalid => 403,
            Self::RoomUnavailable | Self::NotFound => 404,
            Self::AlreadySubmitted
            | Self::RoomNotReady
            | Self::RoomLocked
            | Self::SessionTakenOver
            | Self::AttemptSubmitted
            | Self::AmnestyNotAllowed
            | Self::SetupAlreadyDone
            | Self::InUse
            | Self::CannotModifySelf
            | Self::NameInArchive
            | Self::TeacherHasActiveRooms
            | Self::AiDisabled
            | Self::AiGenerateInProgress
            | Self::AiNotVerified
            | Self::AiSecretKeyMissing => 409,
            Self::ValidationError
            | Self::ColorContrastTooLow
            | Self::WeakPassword
            | Self::AiConnectionFailed => 422,
            Self::RateLimited | Self::AiDailyLimitReached | Self::AiMonthlyLimitReached => 429,
            Self::InternalError => 500,
        }
    }

    /// Wire representation, e.g. `ROOM_UNAVAILABLE`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unauthenticated => "UNAUTHENTICATED",
            Self::Forbidden => "FORBIDDEN",
            Self::ValidationError => "VALIDATION_ERROR",
            Self::RoomUnavailable => "ROOM_UNAVAILABLE",
            Self::AlreadySubmitted => "ALREADY_SUBMITTED",
            Self::RoomNotReady => "ROOM_NOT_READY",
            Self::RoomLocked => "ROOM_LOCKED",
            Self::SessionTakenOver => "SESSION_TAKEN_OVER",
            Self::AttemptSubmitted => "ATTEMPT_SUBMITTED",
            Self::AmnestyNotAllowed => "AMNESTY_NOT_ALLOWED",
            Self::RateLimited => "RATE_LIMITED",
            Self::SetupTokenInvalid => "SETUP_TOKEN_INVALID",
            Self::SetupAlreadyDone => "SETUP_ALREADY_DONE",
            Self::ColorContrastTooLow => "COLOR_CONTRAST_TOO_LOW",
            Self::WeakPassword => "WEAK_PASSWORD",
            Self::InUse => "IN_USE",
            Self::CannotModifySelf => "CANNOT_MODIFY_SELF",
            Self::NameInArchive => "NAME_IN_ARCHIVE",
            Self::TeacherHasActiveRooms => "TEACHER_HAS_ACTIVE_ROOMS",
            Self::AiDisabled => "AI_DISABLED",
            Self::AiDailyLimitReached => "AI_DAILY_LIMIT_REACHED",
            Self::AiMonthlyLimitReached => "AI_MONTHLY_LIMIT_REACHED",
            Self::AiGenerateInProgress => "AI_GENERATE_IN_PROGRESS",
            Self::AiNotVerified => "AI_NOT_VERIFIED",
            Self::AiConnectionFailed => "AI_CONNECTION_FAILED",
            Self::AiSecretKeyMissing => "AI_SECRET_KEY_MISSING",
            Self::NotFound => "NOT_FOUND",
            Self::InternalError => "INTERNAL_ERROR",
        }
    }

    /// Default Indonesian message shown to users (`docs/DESIGN_SYSTEM.md` 7).
    pub const fn default_message(self) -> &'static str {
        match self {
            Self::Unauthenticated => "Silakan masuk terlebih dahulu",
            Self::Forbidden => "Kamu tidak punya akses ke data ini",
            Self::ValidationError => "Data yang dikirim tidak valid",
            Self::RoomUnavailable => "Room tidak tersedia",
            Self::AlreadySubmitted => "Kamu sudah mengerjakan ujian ini",
            Self::RoomNotReady => "Room belum siap diaktifkan",
            Self::RoomLocked => "Soal tidak bisa diubah setelah ujian diaktifkan",
            Self::SessionTakenOver => "Ujian dibuka di tempat lain",
            Self::AttemptSubmitted => "Jawaban sudah terkirim",
            Self::AmnestyNotAllowed => {
                "Amnesti tidak bisa diberikan. Waktu siswa ini sudah habis atau ujiannya sudah dikirim."
            }
            Self::RateLimited => "Coba lagi sebentar",
            Self::SetupTokenInvalid => "Kode setup tidak cocok. Lihat output install.sh di server.",
            Self::SetupAlreadyDone => "Setup awal sudah selesai",
            Self::ColorContrastTooLow => {
                "Warna ini terlalu terang/gelap untuk dibaca. Pilih warna lain."
            }
            // Keputusan PM (S1): aturan password hanya panjang minimal 8 karakter.
            Self::WeakPassword => "Password minimal 8 karakter.",
            Self::InUse => {
                "Kelas ini sudah dipakai. Arsipkan saja supaya riwayat nilai tetap aman."
            }
            Self::CannotModifySelf => "Akun super admin tidak bisa dinonaktifkan.",
            Self::NameInArchive => "Nama ini sudah ada di arsip. Pulihkan atau pakai nama lain.",
            Self::TeacherHasActiveRooms => {
                "Guru ini masih punya room aktif. Konfirmasi dulu untuk menutupnya."
            }
            Self::AiDisabled => "Fitur AI sedang tidak tersedia. Hubungi admin sekolah.",
            Self::AiDailyLimitReached => {
                "Batas buat soal dengan AI hari ini sudah tercapai. Coba lagi besok."
            }
            Self::AiMonthlyLimitReached => {
                "Batas pemakaian AI sekolah bulan ini sudah tercapai. Hubungi admin sekolah."
            }
            Self::AiGenerateInProgress => "Masih ada permintaan buat soal yang berjalan.",
            Self::AiNotVerified => "Uji koneksi dulu sebelum menyimpan.",
            Self::AiConnectionFailed => {
                "Endpoint tidak bisa dihubungi. Periksa alamatnya dan koneksi internet server."
            }
            Self::AiSecretKeyMissing => {
                "Kunci enkripsi AI_SECRET_KEY belum diatur di .env server. Jalankan ./upgrade.sh atau lihat docs/INSTALL.md."
            }
            Self::NotFound => "Halaman tidak ditemukan",
            Self::InternalError => "Terjadi kesalahan di server. Coba lagi sebentar.",
        }
    }
}

/// Per-field detail attached to `VALIDATION_ERROR` (`docs/TRD.md` 12.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldError {
    /// Nama field di body request, mis. `admin_username`.
    pub field: String,
    /// Pesan untuk pengguna dalam Bahasa Indonesia.
    pub message: String,
}

impl FieldError {
    pub fn new(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            message: message.into(),
        }
    }
}

/// A business-rule violation carrying its catalogue code.
#[derive(Debug, Clone, Error, PartialEq, Eq)]
#[error("{code:?}: {message}")]
pub struct DomainError {
    pub code: ErrorCode,
    pub message: String,
    /// Only populated for `VALIDATION_ERROR`.
    pub fields: Vec<FieldError>,
}

impl DomainError {
    pub fn new(code: ErrorCode) -> Self {
        Self {
            code,
            message: code.default_message().to_owned(),
            fields: Vec::new(),
        }
    }

    pub fn with_message(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            fields: Vec::new(),
        }
    }

    /// `VALIDATION_ERROR` listing every invalid field; the top-level message
    /// repeats the first field's message so simple clients can show one line.
    pub fn validation(fields: Vec<FieldError>) -> Self {
        let message = fields
            .first()
            .map(|f| f.message.clone())
            .unwrap_or_else(|| ErrorCode::ValidationError.default_message().to_owned());
        Self {
            code: ErrorCode::ValidationError,
            message,
            fields,
        }
    }
}

impl From<ErrorCode> for DomainError {
    fn from(code: ErrorCode) -> Self {
        Self::new(code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_codes_follow_trd_catalogue() {
        assert_eq!(ErrorCode::Unauthenticated.http_status(), 401);
        assert_eq!(ErrorCode::Forbidden.http_status(), 403);
        assert_eq!(ErrorCode::SetupTokenInvalid.http_status(), 403);
        assert_eq!(ErrorCode::RoomUnavailable.http_status(), 404);
        assert_eq!(ErrorCode::AlreadySubmitted.http_status(), 409);
        assert_eq!(ErrorCode::SetupAlreadyDone.http_status(), 409);
        assert_eq!(ErrorCode::NameInArchive.http_status(), 409);
        assert_eq!(ErrorCode::TeacherHasActiveRooms.http_status(), 409);
        assert_eq!(ErrorCode::ColorContrastTooLow.http_status(), 422);
        assert_eq!(ErrorCode::ValidationError.http_status(), 422);
        assert_eq!(ErrorCode::WeakPassword.http_status(), 422);
        assert_eq!(ErrorCode::RateLimited.http_status(), 429);
        assert_eq!(ErrorCode::AiDisabled.http_status(), 409);
        assert_eq!(ErrorCode::AiGenerateInProgress.http_status(), 409);
        assert_eq!(ErrorCode::AiNotVerified.http_status(), 409);
        assert_eq!(ErrorCode::AiSecretKeyMissing.http_status(), 409);
        assert_eq!(ErrorCode::AiConnectionFailed.http_status(), 422);
        assert_eq!(ErrorCode::AiDailyLimitReached.http_status(), 429);
        assert_eq!(ErrorCode::AiMonthlyLimitReached.http_status(), 429);
    }

    #[test]
    fn ai_codes_use_approved_microcopy() {
        assert_eq!(
            ErrorCode::AiNotVerified.default_message(),
            "Uji koneksi dulu sebelum menyimpan."
        );
        assert_eq!(
            ErrorCode::AiMonthlyLimitReached.default_message(),
            "Batas pemakaian AI sekolah bulan ini sudah tercapai. Hubungi admin sekolah."
        );
        assert_eq!(
            ErrorCode::AiSecretKeyMissing.as_str(),
            "AI_SECRET_KEY_MISSING"
        );
    }

    #[test]
    fn wire_name_matches_serde_and_as_str() {
        let json = serde_json::to_string(&ErrorCode::RoomUnavailable).unwrap();
        assert_eq!(json, "\"ROOM_UNAVAILABLE\"");
        assert_eq!(ErrorCode::RoomUnavailable.as_str(), "ROOM_UNAVAILABLE");
    }

    #[test]
    fn room_unavailable_uses_standard_microcopy() {
        let err = DomainError::new(ErrorCode::RoomUnavailable);
        assert_eq!(err.message, "Room tidak tersedia");
    }

    #[test]
    fn validation_error_surfaces_first_field_message() {
        let err = DomainError::validation(vec![
            FieldError::new("username", "Username wajib diisi"),
            FieldError::new("password", "Password wajib diisi"),
        ]);
        assert_eq!(err.code, ErrorCode::ValidationError);
        assert_eq!(err.message, "Username wajib diisi");
        assert_eq!(err.fields.len(), 2);
    }
}
