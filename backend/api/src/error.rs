//! Uniform error envelope `{ "code": "...", "message": "...", "fields"?: [...] }`
//! (`docs/TRD.md` 5 and 12.1).

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use boemi_domain::{
    DomainError, ErrorCode, FieldError, ai::ConnectionFailure, grading::SubmitReason,
    rooms::RoomProblem,
};
use boemi_infra::PasswordHashError;
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

/// Per-field detail for `VALIDATION_ERROR`.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct FieldErrorBody {
    /// Nama field di body request, mis. `admin_username`.
    #[schema(example = "admin_username")]
    pub field: String,
    /// Pesan untuk pengguna dalam Bahasa Indonesia.
    #[schema(example = "Wajib diisi")]
    pub message: String,
}

/// Error payload returned by every endpoint.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ErrorBody {
    /// Kode dari katalog TRD 12.1, mis. `ROOM_UNAVAILABLE`.
    #[schema(example = "ROOM_UNAVAILABLE")]
    pub code: &'static str,
    /// Pesan untuk pengguna dalam Bahasa Indonesia.
    #[schema(example = "Room tidak tersedia")]
    pub message: String,
    /// Detail per field; hanya ada pada `VALIDATION_ERROR`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fields: Option<Vec<FieldErrorBody>>,
    /// Id kelas/mapel yang diarsipkan; hanya ada pada `NAME_IN_ARCHIVE` (UI menawarkan Pulihkan).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archived_id: Option<uuid::Uuid>,
    /// Daftar soal yang belum lengkap; hanya ada pada `ROOM_NOT_READY` (FR-06).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problems: Option<Vec<RoomProblem>>,
    /// Cara attempt terkirim; hanya ada pada `ATTEMPT_SUBMITTED` (TRD 5).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub submit_reason: Option<SubmitReason>,
    /// Penyebab uji koneksi gagal; hanya ada pada `AI_CONNECTION_FAILED` (S16).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<ConnectionFailure>,
    /// Kapan jatah atau batas pulih; hanya ada pada `AI_DAILY_LIMIT_REACHED`
    /// dan `AI_MONTHLY_LIMIT_REACHED` (S18).
    #[serde(
        skip_serializing_if = "Option::is_none",
        with = "time::serde::rfc3339::option"
    )]
    pub resets_at: Option<OffsetDateTime>,
    /// Permintaan yang masih berjalan; hanya ada pada `AI_GENERATE_IN_PROGRESS` (S18).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generation_id: Option<uuid::Uuid>,
}

#[derive(Debug)]
pub struct ApiError {
    pub code: ErrorCode,
    pub message: String,
    pub fields: Vec<FieldError>,
    pub archived_id: Option<uuid::Uuid>,
    pub problems: Vec<RoomProblem>,
    pub submit_reason: Option<SubmitReason>,
    pub reason: Option<ConnectionFailure>,
    // Boxed: both are rare, and every handler returns `Result<_, ApiError>`.
    pub resets_at: Option<Box<OffsetDateTime>>,
    pub generation_id: Option<Box<uuid::Uuid>>,
}

impl ApiError {
    pub fn new(code: ErrorCode) -> Self {
        Self {
            code,
            message: code.default_message().to_owned(),
            fields: Vec::new(),
            archived_id: None,
            problems: Vec::new(),
            submit_reason: None,
            reason: None,
            resets_at: None,
            generation_id: None,
        }
    }

    pub fn with_message(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            fields: Vec::new(),
            archived_id: None,
            problems: Vec::new(),
            submit_reason: None,
            reason: None,
            resets_at: None,
            generation_id: None,
        }
    }

    /// `409 ROOM_NOT_READY` listing the questions that block activation
    /// (`docs/TRD.md` 12.1: "daftar soal yang belum lengkap").
    pub fn room_not_ready(problems: Vec<RoomProblem>) -> Self {
        let message = problems
            .first()
            .map(|p| p.message.clone())
            .unwrap_or_else(|| ErrorCode::RoomNotReady.default_message().to_owned());
        Self {
            code: ErrorCode::RoomNotReady,
            message,
            fields: Vec::new(),
            archived_id: None,
            problems,
            submit_reason: None,
            reason: None,
            resets_at: None,
            generation_id: None,
        }
    }

    /// `409 NAME_IN_ARCHIVE` carrying the archived item so the UI can offer
    /// "Pulihkan" (`docs/TRD.md` 6.10).
    pub fn name_in_archive(message: impl Into<String>, archived_id: uuid::Uuid) -> Self {
        Self {
            code: ErrorCode::NameInArchive,
            message: message.into(),
            fields: Vec::new(),
            archived_id: Some(archived_id),
            problems: Vec::new(),
            submit_reason: None,
            reason: None,
            resets_at: None,
            generation_id: None,
        }
    }

    /// `409 ATTEMPT_SUBMITTED` carrying how the attempt ended, so the client
    /// shows the matching message (`docs/TRD.md` 5).
    pub fn attempt_submitted(reason: Option<SubmitReason>) -> Self {
        Self {
            code: ErrorCode::AttemptSubmitted,
            message: ErrorCode::AttemptSubmitted.default_message().to_owned(),
            fields: Vec::new(),
            archived_id: None,
            problems: Vec::new(),
            submit_reason: reason,
            reason: None,
            resets_at: None,
            generation_id: None,
        }
    }

    /// `422 AI_CONNECTION_FAILED` with a fixed reason code; the provider's own
    /// error body is never forwarded (`docs/TRD.md` 7).
    pub fn ai_connection_failed(reason: ConnectionFailure) -> Self {
        Self {
            reason: Some(reason),
            ..Self::with_message(ErrorCode::AiConnectionFailed, reason.message())
        }
    }

    /// `429 AI_DAILY_LIMIT_REACHED` / `AI_MONTHLY_LIMIT_REACHED` with the
    /// moment the quota is back (`docs/TRD.md` 12.1).
    pub fn ai_limit_reached(code: ErrorCode, resets_at: OffsetDateTime) -> Self {
        Self {
            resets_at: Some(Box::new(resets_at)),
            ..Self::new(code)
        }
    }

    /// `409 AI_GENERATE_IN_PROGRESS` naming the running request so the
    /// client can open it (FR-93).
    pub fn ai_generate_in_progress(generation_id: Option<uuid::Uuid>) -> Self {
        Self {
            generation_id: generation_id.map(Box::new),
            ..Self::new(ErrorCode::AiGenerateInProgress)
        }
    }

    /// `422 VALIDATION_ERROR` for a single field.
    pub fn field(field: &str, message: impl Into<String>) -> Self {
        DomainError::validation(vec![FieldError::new(field, message)]).into()
    }

    pub fn status(&self) -> StatusCode {
        StatusCode::from_u16(self.code.http_status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)
    }
}

impl From<DomainError> for ApiError {
    fn from(err: DomainError) -> Self {
        Self {
            code: err.code,
            message: err.message,
            fields: err.fields,
            archived_id: None,
            problems: Vec::new(),
            submit_reason: None,
            reason: None,
            resets_at: None,
            generation_id: None,
        }
    }
}

impl From<boemi_infra::ImageStoreError> for ApiError {
    fn from(err: boemi_infra::ImageStoreError) -> Self {
        match err {
            boemi_infra::ImageStoreError::NotFound(_) => Self::new(ErrorCode::NotFound),
            other => {
                tracing::error!(error = %other, "image store error");
                Self::new(ErrorCode::InternalError)
            }
        }
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(err: sqlx::Error) -> Self {
        tracing::error!(error = %err, "database error");
        Self::new(ErrorCode::InternalError)
    }
}

impl From<PasswordHashError> for ApiError {
    fn from(err: PasswordHashError) -> Self {
        tracing::error!(error = %err, "password hashing error");
        Self::new(ErrorCode::InternalError)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status();
        let fields = if self.fields.is_empty() {
            None
        } else {
            Some(
                self.fields
                    .into_iter()
                    .map(|f| FieldErrorBody {
                        field: f.field,
                        message: f.message,
                    })
                    .collect(),
            )
        };
        let body = ErrorBody {
            code: self.code.as_str(),
            message: self.message,
            fields,
            archived_id: self.archived_id,
            problems: if self.problems.is_empty() {
                None
            } else {
                Some(self.problems)
            },
            submit_reason: self.submit_reason,
            reason: self.reason,
            resets_at: self.resets_at.map(|at| *at),
            generation_id: self.generation_id.map(|id| *id),
        };
        (status, Json(body)).into_response()
    }
}

/// Fallback for unknown routes: JSON instead of Axum's empty 404.
pub async fn not_found() -> ApiError {
    ApiError::new(ErrorCode::NotFound)
}

/// Converts a handler panic into the standard envelope (details stay in logs).
pub fn panic_response(err: Box<dyn std::any::Any + Send + 'static>) -> Response {
    let detail = err
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| err.downcast_ref::<&str>().copied())
        .unwrap_or("unknown panic");
    tracing::error!(detail, "handler panicked");
    ApiError::new(ErrorCode::InternalError).into_response()
}
