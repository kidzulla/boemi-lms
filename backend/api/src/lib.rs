//! HTTP layer of Boemi LMS. `build_router` is shared by the binary and the
//! integration tests; `ApiDoc` is the single OpenAPI source (`docs/TRD.md` 12.1).

pub mod admin_cli;
pub mod ai;
pub mod auth;
pub mod error;
pub mod metrics;
pub mod monitor_hub;
pub mod routes;
pub mod seed;
pub mod services;
pub mod state;

use std::time::Duration;

use axum::{Router, http::HeaderName, middleware};
use tower_http::{
    catch_panic::CatchPanicLayer,
    compression::CompressionLayer,
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    timeout::TimeoutLayer,
    trace::TraceLayer,
};
use utoipa::OpenApi;

pub use error::{ApiError, ErrorBody};
pub use state::{AppState, StateError};

/// Prefix of every versioned endpoint (`docs/TRD.md` 5).
pub const API_PREFIX: &str = "/api/v1";

const REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Boemi LMS API",
        description = "Modul kuis & ujian LMS. Self-hosted, satu instalasi = satu sekolah.",
        license(name = "Proprietary")
    ),
    servers((url = "/api/v1")),
    paths(
        routes::health::health,
        routes::setup::setup_status,
        routes::setup::run_setup,
        routes::auth::login,
        routes::auth::logout,
        routes::auth::me,
        routes::branding::branding,
        routes::branding::image,
        routes::admin::summary::summary,
        routes::admin::system::system,
        routes::admin::classes::list,
        routes::admin::classes::create,
        routes::admin::classes::detail,
        routes::admin::classes::update,
        routes::admin::classes::delete,
        routes::admin::classes::archive,
        routes::admin::classes::restore,
        routes::admin::subjects::list,
        routes::admin::subjects::create,
        routes::admin::subjects::detail,
        routes::admin::subjects::update,
        routes::admin::subjects::delete,
        routes::admin::subjects::archive,
        routes::admin::subjects::restore,
        routes::admin::teaching::show,
        routes::admin::teaching::replace,
        routes::admin::teachers::list,
        routes::admin::teachers::create,
        routes::admin::teachers::detail,
        routes::admin::teachers::update,
        routes::admin::teachers::reset_password,
        routes::admin::teachers::deactivate,
        routes::admin::teachers::activate,
        routes::admin::proctors::list,
        routes::admin::proctors::create,
        routes::admin::proctors::detail,
        routes::admin::proctors::update,
        routes::admin::proctors::reset_password,
        routes::admin::proctors::deactivate,
        routes::admin::proctors::activate,
        routes::admin::students::list,
        routes::admin::students::create,
        routes::admin::students::import,
        routes::admin::students::bulk_update,
        routes::admin::students::detail,
        routes::admin::students::update,
        routes::admin::students::reset_password,
        routes::admin::students::deactivate,
        routes::admin::students::activate,
        routes::admin::school_profile::show,
        routes::admin::school_profile::update,
        routes::admin::school_profile::upload_logo,
        routes::admin::school_profile::delete_logo,
        routes::admin::school_profile::upload_login_bg,
        routes::admin::school_profile::delete_login_bg,
        routes::admin::ai::show,
        routes::admin::ai::test,
        routes::admin::ai::save,
        routes::admin::ai::enable,
        routes::admin::ai::disable,
        routes::admin::ai::remove,
        routes::admin::ai::usage,
        routes::teacher::ai::ai_status,
        routes::teacher::ai_generations::create,
        routes::teacher::ai_generations::show,
        routes::teacher::ai_generations::confirm,
        routes::teacher::ai_generations::cancel,
        routes::teacher::ai_generations::discard,
        routes::teacher::letterhead::school_letterhead,
        routes::teacher::rooms::assignments,
        routes::teacher::rooms::list,
        routes::teacher::rooms::create,
        routes::teacher::rooms::detail,
        routes::teacher::rooms::update,
        routes::teacher::rooms::preview,
        routes::teacher::rooms::activate,
        routes::teacher::rooms::deactivate,
        routes::teacher::rooms::close,
        routes::teacher::rooms::duplicate,
        routes::teacher::rooms::raise_focus_limit,
        routes::teacher::rooms::grant_amnesty,
        routes::teacher::reports::progress,
        routes::teacher::reports::results,
        routes::teacher::reports::results_xlsx,
        routes::teacher::questions::list,
        routes::teacher::questions::create,
        routes::teacher::questions::create_batch,
        routes::teacher::questions::update,
        routes::teacher::questions::delete,
        routes::teacher::questions::reorder,
        routes::media::upload,
        routes::media::signed_image,
        routes::student::room_info,
        routes::student::start_attempt,
        routes::student::save_answer,
        routes::student::submit_attempt,
        routes::student::attempt_state,
        routes::student::report_violation,
        routes::student::history_list,
        routes::student::history_detail,
        routes::monitor::room,
        routes::monitor::snapshot,
        routes::monitor::events,
    ),
    components(schemas(
        routes::health::HealthResponse,
        routes::setup::SetupStatusResponse,
        routes::setup::SetupRequest,
        routes::setup::SetupResponse,
        routes::auth::LoginRequest,
        routes::auth::MeResponse,
        routes::auth::SchoolSummary,
        routes::branding::BrandingResponse,
        routes::admin::ArchiveFilter,
        routes::admin::AccountFilter,
        routes::admin::PageMeta,
        routes::admin::summary::SummaryResponse,
        routes::admin::summary::SetupChecklist,
        routes::admin::system::SystemResponse,
        routes::admin::system::BackupStatus,
        routes::admin::system::DiskUsage,
        routes::admin::system::UpdateCheckStatus,
        routes::admin::system::UpdateInfo,
        routes::admin::classes::ClassItem,
        routes::admin::classes::ClassListResponse,
        routes::admin::classes::CreateClassRequest,
        routes::admin::classes::UpdateClassRequest,
        routes::admin::subjects::SubjectItem,
        routes::admin::subjects::SubjectListResponse,
        routes::admin::subjects::CreateSubjectRequest,
        routes::admin::subjects::UpdateSubjectRequest,
        routes::admin::teaching::SubjectRef,
        routes::admin::teaching::TeacherOption,
        routes::admin::teaching::ClassAssignment,
        routes::admin::teaching::TeachingAssignmentsResponse,
        routes::admin::teaching::AssignmentInput,
        routes::admin::teaching::ReplaceAssignmentsRequest,
        routes::admin::teachers::TeachingSummary,
        routes::admin::teachers::TeacherItem,
        routes::admin::teachers::ActiveRoomSummary,
        routes::admin::teachers::TeacherDetail,
        routes::admin::teachers::TeacherListResponse,
        routes::admin::teachers::CreateTeacherRequest,
        routes::admin::teachers::UpdateTeacherRequest,
        routes::admin::teachers::ResetPasswordRequest,
        routes::admin::teachers::DeactivateTeacherRequest,
        routes::admin::teachers::DeactivateTeacherResponse,
        routes::admin::proctors::ProctorItem,
        routes::admin::proctors::ProctorListResponse,
        routes::admin::proctors::CreateProctorRequest,
        routes::admin::proctors::UpdateProctorRequest,
        routes::admin::students::StudentItem,
        routes::admin::students::StudentListResponse,
        routes::admin::students::CreateStudentRequest,
        routes::admin::students::UpdateStudentRequest,
        routes::admin::students::StudentImportRequest,
        routes::admin::students::StudentBulkUpdateItem,
        routes::admin::students::StudentBulkUpdateRequest,
        routes::admin::students::BulkRowError,
        routes::admin::students::StudentBulkResponse,
        routes::admin::school_profile::SchoolProfileResponse,
        routes::admin::school_profile::UpdateSchoolProfileRequest,
        routes::admin::school_profile::ImageUploadForm,
        routes::admin::ai::AiConfigResponse,
        routes::admin::ai::AiTestRequest,
        routes::admin::ai::AiTestResponse,
        routes::admin::ai::SaveAiConfigRequest,
        routes::admin::ai::AiUsageCounts,
        routes::admin::ai::AiUsageRow,
        routes::admin::ai::AiUsageResponse,
        routes::teacher::ai::AiStatusResponse,
        routes::teacher::ai::AiUnavailableReason,
        routes::teacher::ai_generations::GenerationResponse,
        routes::teacher::questions::BatchQuestionsRequest,
        routes::teacher::questions::BatchQuestionsResponse,
        boemi_domain::ai::generation::GenerateParams,
        boemi_domain::ai::generation::Level,
        boemi_domain::ai::generation::Difficulty,
        boemi_domain::ai::generation::GenerationStatus,
        boemi_domain::ai::generation::GenerationErrorCode,
        boemi_domain::ai::generation::Verdict,
        boemi_domain::ai::generation::Relevance,
        boemi_domain::ai::generation::Draft,
        boemi_domain::ai::generation::DraftOption,
        boemi_domain::ai::Provider,
        boemi_domain::ai::Currency,
        boemi_domain::ai::FeatureStatus,
        boemi_domain::ai::ConnectionFailure,
        boemi_domain::ai::MonthlyLevel,
        boemi_domain::ai::UsagePeriod,
        ai::pricing::PriceSource,
        routes::teacher::letterhead::SchoolLetterheadResponse,
        routes::teacher::RoomSubject,
        routes::teacher::RoomClass,
        routes::teacher::TeacherAssignment,
        routes::teacher::TeacherAssignmentsResponse,
        routes::teacher::RoomProgress,
        routes::teacher::RoomItem,
        routes::teacher::RoomListResponse,
        routes::teacher::CreateRoomRequest,
        routes::teacher::UpdateRoomRequest,
        routes::teacher::rooms::PreviewRoom,
        routes::teacher::rooms::PreviewResponse,
        routes::teacher::rooms::CloseRoomResponse,
        routes::teacher::rooms::FocusLimitRequest,
        routes::teacher::rooms::AmnestyOutcome,
        routes::teacher::rooms::AmnestyResponse,
        routes::teacher::reports::ProgressCounts,
        routes::teacher::reports::ProgressRow,
        routes::teacher::reports::RoomProgressResponse,
        routes::teacher::reports::ResultsSummary,
        routes::teacher::reports::ResultRow,
        routes::teacher::reports::RoomResultsResponse,
        routes::teacher::questions::QuestionOptionItem,
        routes::teacher::questions::TeacherQuestion,
        routes::teacher::questions::QuestionListResponse,
        routes::teacher::questions::OptionInputBody,
        routes::teacher::questions::QuestionInputBody,
        routes::teacher::questions::ReorderQuestionsRequest,
        routes::exam::StudentOption,
        routes::exam::StudentQuestion,
        routes::media::ImageUploadResponse,
        routes::student::ExamRoomInfo,
        routes::student::ExamSavedAnswer,
        routes::student::ExamAttemptResponse,
        routes::student::ExamSaveAnswerRequest,
        routes::student::ExamSaveAnswerResponse,
        routes::student::ExamSubmitResponse,
        routes::student::ExamAttemptStatus,
        routes::student::ExamStateResponse,
        routes::student::ExamViolationRequest,
        routes::student::ExamViolationResponse,
        routes::student::ViolationOutcome,
        routes::student::HistoryWaiting,
        routes::student::HistoryScored,
        routes::student::HistoryResult,
        routes::student::StudentHistoryItem,
        routes::student::StudentHistoryResponse,
        routes::student::StudentHistoryDetail,
        routes::monitor::MonitorRoomInfo,
        routes::monitor::MonitorRoom,
        routes::monitor::MonitorParticipant,
        routes::monitor::MonitorSnapshot,
        routes::monitor::MonitorParticipantEvent,
        routes::monitor::MonitorRoomClosedEvent,
        boemi_domain::monitor::MonitorEventCause,
        boemi_domain::monitor::MonitorStatus,
        boemi_domain::monitor::MonitorRoomStatus,
        boemi_domain::exam::HistoryStatus,
        boemi_domain::exam::ViolationKind,
        boemi_domain::grading::SubmitReason,
        boemi_domain::reports::ParticipantStatus,
        boemi_domain::rooms::RoomStatus,
        boemi_domain::rooms::RoomProblem,
        boemi_domain::rooms::RoomProblemKind,
        boemi_domain::auth::Role,
        boemi_domain::auth::AccountStatus,
        error::ErrorBody,
        error::FieldErrorBody,
    )),
    tags(
        (name = "system", description = "Kesehatan dan info sistem"),
        (name = "setup", description = "Wizard setup awal, sekali per instalasi (ADR-08)"),
        (name = "auth", description = "Login, logout, dan profil akun (cookie sesi)"),
        (name = "public", description = "Tanpa login: identitas sekolah (ADR-10)"),
        (name = "admin", description = "Super admin: master data, akun guru/siswa/pengawas, profil & tampilan sekolah (FR-41–FR-50, FR-54)"),
        (name = "teacher", description = "Guru: room & soal (FR-01–FR-15), aktivasi/tutup/duplikasi (FR-05–FR-10), progres & rekap (slice berikutnya)"),
        (name = "media", description = "Upload gambar soal (pipeline 6.9) dan URL bertanda tangan (TRD 7)"),
        (name = "student", description = "Siswa: masuk room, mengerjakan, autosave, kirim (FR-16–FR-27); riwayat & nilai (S7)"),
        (name = "monitor", description = "Mode pengawas, hanya-baca: pengawas dan guru memantau room Aktif lewat Room ID tanpa nilai/NISN/jawaban (S11, ADR-15, FR-55–FR-64); pembaruan real-time lewat SSE (S13, ADR-16)"),
    )
)]
pub struct ApiDoc;

/// Builds the full application router with middleware.
pub fn build_router(state: AppState) -> Router {
    let api = Router::new()
        .merge(routes::health::router())
        .merge(routes::setup::router())
        .merge(routes::auth::router(&state))
        .merge(routes::branding::router())
        .merge(routes::admin::router())
        .merge(routes::teacher::router())
        .merge(routes::media::router())
        .merge(routes::student::router())
        .merge(routes::monitor::router())
        // Latency per matched route for `/metrics` (TRD 8); 404s stay out.
        .route_layer(middleware::from_fn_with_state(
            state.metrics.clone(),
            metrics::track,
        ))
        .fallback(error::not_found)
        // CSRF header check for every mutating request under /api/v1 (TRD 7).
        .layer(middleware::from_fn(auth::csrf::require_requested_with));

    Router::new()
        // `/health` is also exposed at the root for uptime monitors (TRD 8).
        .merge(routes::health::router())
        .nest(API_PREFIX, api)
        .fallback(error::not_found)
        .layer(CompressionLayer::new())
        .layer(TimeoutLayer::with_status_code(
            axum::http::StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(30),
        ))
        // The SSE stream (S13) is merged after the two layers above: a
        // dashboard stays connected for hours and must never be cut at 30 s
        // or held back by a compressor (`docs/TRD.md` 6.11 Infrastruktur).
        .merge(routes::monitor::events_router())
        .layer(CatchPanicLayer::custom(error::panic_response))
        .layer(PropagateRequestIdLayer::new(REQUEST_ID))
        .layer(TraceLayer::new_for_http())
        .layer(SetRequestIdLayer::new(REQUEST_ID, MakeRequestUuid))
        .with_state(state)
}
