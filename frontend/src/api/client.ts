import createClient from "openapi-fetch";

import type { components, paths } from "./schema";

export type ApiErrorBody = components["schemas"]["ErrorBody"];
export type MeResponse = components["schemas"]["MeResponse"];
export type BrandingResponse = components["schemas"]["BrandingResponse"];
export type SetupRequest = components["schemas"]["SetupRequest"];
export type Role = components["schemas"]["Role"];
export type FieldErrorBody = components["schemas"]["FieldErrorBody"];

// Super admin (S2)
export type SummaryResponse = components["schemas"]["SummaryResponse"];
export type SystemResponse = components["schemas"]["SystemResponse"];
export type ArchiveFilter = components["schemas"]["ArchiveFilter"];
export type AccountFilter = components["schemas"]["AccountFilter"];
export type AccountStatus = components["schemas"]["AccountStatus"];
export type PageMeta = components["schemas"]["PageMeta"];
export type ClassItem = components["schemas"]["ClassItem"];
export type ClassListResponse = components["schemas"]["ClassListResponse"];
export type CreateClassRequest = components["schemas"]["CreateClassRequest"];
export type UpdateClassRequest = components["schemas"]["UpdateClassRequest"];
export type SubjectItem = components["schemas"]["SubjectItem"];
export type SubjectListResponse = components["schemas"]["SubjectListResponse"];
export type CreateSubjectRequest = components["schemas"]["CreateSubjectRequest"];
export type UpdateSubjectRequest = components["schemas"]["UpdateSubjectRequest"];
export type TeachingAssignmentsResponse = components["schemas"]["TeachingAssignmentsResponse"];
export type ReplaceAssignmentsRequest = components["schemas"]["ReplaceAssignmentsRequest"];
export type AssignmentInput = components["schemas"]["AssignmentInput"];
export type ClassAssignment = components["schemas"]["ClassAssignment"];
export type TeacherOption = components["schemas"]["TeacherOption"];
export type ProctorItem = components["schemas"]["ProctorItem"];
export type ProctorListResponse = components["schemas"]["ProctorListResponse"];
export type CreateProctorRequest = components["schemas"]["CreateProctorRequest"];
export type UpdateProctorRequest = components["schemas"]["UpdateProctorRequest"];
export type TeacherItem = components["schemas"]["TeacherItem"];
export type TeacherDetail = components["schemas"]["TeacherDetail"];
export type TeacherListResponse = components["schemas"]["TeacherListResponse"];
export type CreateTeacherRequest = components["schemas"]["CreateTeacherRequest"];
export type UpdateTeacherRequest = components["schemas"]["UpdateTeacherRequest"];
export type DeactivateTeacherRequest = components["schemas"]["DeactivateTeacherRequest"];
export type DeactivateTeacherResponse = components["schemas"]["DeactivateTeacherResponse"];
export type ActiveRoomSummary = components["schemas"]["ActiveRoomSummary"];
export type TeachingSummary = components["schemas"]["TeachingSummary"];
export type StudentItem = components["schemas"]["StudentItem"];
export type StudentListResponse = components["schemas"]["StudentListResponse"];
export type CreateStudentRequest = components["schemas"]["CreateStudentRequest"];
export type UpdateStudentRequest = components["schemas"]["UpdateStudentRequest"];
export type ResetPasswordRequest = components["schemas"]["ResetPasswordRequest"];
export type SchoolProfileResponse = components["schemas"]["SchoolProfileResponse"];
export type UpdateSchoolProfileRequest = components["schemas"]["UpdateSchoolProfileRequest"];

// Guru (S3)
export type RoomStatus = components["schemas"]["RoomStatus"];
export type RoomItem = components["schemas"]["RoomItem"];
export type RoomListResponse = components["schemas"]["RoomListResponse"];
export type RoomProgress = components["schemas"]["RoomProgress"];
export type CreateRoomRequest = components["schemas"]["CreateRoomRequest"];
export type UpdateRoomRequest = components["schemas"]["UpdateRoomRequest"];
export type RoomSubject = components["schemas"]["RoomSubject"];
export type RoomClass = components["schemas"]["RoomClass"];
export type TeacherAssignment = components["schemas"]["TeacherAssignment"];
export type TeacherAssignmentsResponse = components["schemas"]["TeacherAssignmentsResponse"];
export type TeacherQuestion = components["schemas"]["TeacherQuestion"];
/** Opsi jawaban beserta kunci (diturunkan dari TeacherQuestion agar tidak bentrok nama skema). */
export type QuestionOptionItem = TeacherQuestion["options"][number];
export type QuestionListResponse = components["schemas"]["QuestionListResponse"];
/** Kop sekolah untuk naskah soal hasil ekspor (S21). */
export type SchoolLetterhead = components["schemas"]["SchoolLetterheadResponse"];
export type QuestionInputBody = components["schemas"]["QuestionInputBody"];
export type OptionInputBody = components["schemas"]["OptionInputBody"];
export type ReorderQuestionsRequest = components["schemas"]["ReorderQuestionsRequest"];
export type PreviewResponse = components["schemas"]["PreviewResponse"];
export type PreviewRoom = components["schemas"]["PreviewRoom"];
export type StudentQuestion = components["schemas"]["StudentQuestion"];
export type StudentOption = components["schemas"]["StudentOption"];
export type ImageUploadResponse = components["schemas"]["ImageUploadResponse"];
export type CloseRoomResponse = components["schemas"]["CloseRoomResponse"];
export type RoomProblem = components["schemas"]["RoomProblem"];
export type RoomProblemKind = components["schemas"]["RoomProblemKind"];

// Siswa (S5)
export type SubmitReason = components["schemas"]["SubmitReason"];
export type ExamRoomInfo = components["schemas"]["ExamRoomInfo"];
export type ExamAttemptResponse = components["schemas"]["ExamAttemptResponse"];
export type ExamSavedAnswer = components["schemas"]["ExamSavedAnswer"];
export type ExamSaveAnswerRequest = components["schemas"]["ExamSaveAnswerRequest"];
export type ExamSaveAnswerResponse = components["schemas"]["ExamSaveAnswerResponse"];
export type ExamSubmitResponse = components["schemas"]["ExamSubmitResponse"];
export type ExamStateResponse = components["schemas"]["ExamStateResponse"];
export type ExamAttemptStatus = components["schemas"]["ExamAttemptStatus"];

// Ketahanan ujian (S6)
export type ViolationKind = components["schemas"]["ViolationKind"];
export type ViolationOutcome = components["schemas"]["ViolationOutcome"];
export type ExamViolationRequest = components["schemas"]["ExamViolationRequest"];
export type ExamViolationResponse = components["schemas"]["ExamViolationResponse"];

// Riwayat & nilai siswa (S7)
export type HistoryStatus = components["schemas"]["HistoryStatus"];
export type HistoryResult = components["schemas"]["HistoryResult"];
export type StudentHistoryItem = components["schemas"]["StudentHistoryItem"];
export type StudentHistoryResponse = components["schemas"]["StudentHistoryResponse"];
export type StudentHistoryDetail = components["schemas"]["StudentHistoryDetail"];

// Progres, rekap & unduhan .xlsx guru (S8)
export type ParticipantStatus = components["schemas"]["ParticipantStatus"];
export type ProgressCounts = components["schemas"]["ProgressCounts"];
export type ProgressRow = components["schemas"]["ProgressRow"];
export type RoomProgressResponse = components["schemas"]["RoomProgressResponse"];
export type ResultsSummary = components["schemas"]["ResultsSummary"];
export type ResultRow = components["schemas"]["ResultRow"];
export type RoomResultsResponse = components["schemas"]["RoomResultsResponse"];

// Mode pengawas (S11)
export type MonitorRoomInfo = components["schemas"]["MonitorRoomInfo"];
export type MonitorRoom = components["schemas"]["MonitorRoom"];
export type MonitorRoomStatus = components["schemas"]["MonitorRoomStatus"];
export type MonitorParticipant = components["schemas"]["MonitorParticipant"];
export type MonitorSnapshot = components["schemas"]["MonitorSnapshot"];
export type MonitorStatus = components["schemas"]["MonitorStatus"];
// Pembaruan real-time (S13, ADR-16)
export type MonitorParticipantEvent = components["schemas"]["MonitorParticipantEvent"];
export type MonitorRoomClosedEvent = components["schemas"]["MonitorRoomClosedEvent"];

// Asisten AI (S16, ADR-20)
export type AiConfigResponse = components["schemas"]["AiConfigResponse"];
export type AiTestRequest = components["schemas"]["AiTestRequest"];
export type AiTestResponse = components["schemas"]["AiTestResponse"];
export type SaveAiConfigRequest = components["schemas"]["SaveAiConfigRequest"];
export type AiUsageResponse = components["schemas"]["AiUsageResponse"];
export type AiUsageRow = components["schemas"]["AiUsageRow"];
export type AiUsageCounts = components["schemas"]["AiUsageCounts"];
export type AiProvider = components["schemas"]["Provider"];
export type AiFeatureStatus = components["schemas"]["FeatureStatus"];
export type AiUsagePeriod = components["schemas"]["UsagePeriod"];
export type AiConnectionFailure = components["schemas"]["ConnectionFailure"];

// Buat soal dengan AI di editor guru (S18, S19)
export type AiStatusResponse = components["schemas"]["AiStatusResponse"];
export type AiGenerateParams = components["schemas"]["GenerateParams"];
export type AiGenerationResponse = components["schemas"]["GenerationResponse"];
export type AiGenerationStatus = components["schemas"]["GenerationStatus"];
export type AiGenerationErrorCode = components["schemas"]["GenerationErrorCode"];
export type AiRelevance = components["schemas"]["Relevance"];
export type AiDifficulty = components["schemas"]["Difficulty"];
/** Draf di layar tinjauan: dengan URL bertanda tangan untuk gambarnya (S20). */
export type AiDraft = components["schemas"]["GenerationDraft"];
export type AiBatchQuestionsRequest = components["schemas"]["BatchQuestionsRequest"];

/** Klien API bertipe dari contracts/openapi.yaml (dibangkitkan `pnpm openapi`). */
export const api = createClient<paths>({
  baseUrl: "/api/v1",
  credentials: "same-origin",
});

// CSRF (docs/TRD.md 7): setiap request yang mengubah data wajib membawa
// X-Requested-With; browser tidak menambahkannya pada form lintas situs.
api.use({
  onRequest({ request }) {
    if (request.method !== "GET" && request.method !== "HEAD") {
      request.headers.set("X-Requested-With", "XMLHttpRequest");
    }
    return request;
  },
});

export const NETWORK_ERROR_MESSAGE = "Tidak bisa terhubung ke server. Coba lagi.";

/** Error yang dilempar hook mutasi: membawa kode katalog TRD 12.1 bila ada. */
export class ApiError extends Error {
  readonly code: string;
  readonly status: number;
  readonly fields: ApiErrorBody["fields"];
  /** Id kelas/mapel di arsip; hanya pada `NAME_IN_ARCHIVE` (UI menawarkan Pulihkan). */
  readonly archivedId: string | null;
  /** Soal yang belum lengkap; hanya pada `ROOM_NOT_READY` (FR-06). */
  readonly problems: RoomProblem[];
  /** Cara attempt terkirim; hanya pada `ATTEMPT_SUBMITTED` (TRD 5). */
  readonly submitReason: SubmitReason | null;
  /** Penyebab uji koneksi gagal; hanya pada `AI_CONNECTION_FAILED` (S16). */
  readonly reason: AiConnectionFailure | null;
  /** Permintaan yang masih berjalan; hanya pada `AI_GENERATE_IN_PROGRESS` (S18). */
  readonly generationId: string | null;
  /** Kapan jatah atau batas pulih; hanya pada `AI_DAILY_LIMIT_REACHED` / `AI_MONTHLY_LIMIT_REACHED`. */
  readonly resetsAt: string | null;

  constructor(status: number, body: ApiErrorBody | undefined) {
    super(body?.message ?? NETWORK_ERROR_MESSAGE);
    this.name = "ApiError";
    this.status = status;
    this.code = body?.code ?? "NETWORK_ERROR";
    this.fields = body?.fields ?? null;
    this.archivedId = body?.archived_id ?? null;
    this.problems = body?.problems ?? [];
    this.submitReason = body?.submit_reason ?? null;
    this.reason = body?.reason ?? null;
    this.generationId = body?.generation_id ?? null;
    this.resetsAt = body?.resets_at ?? null;
  }
}

/** Pesan untuk pengguna dari error apa pun (ApiError, Error jaringan, lainnya). */
export function errorMessage(error: unknown): string {
  if (error instanceof ApiError) return error.message;
  return NETWORK_ERROR_MESSAGE;
}
