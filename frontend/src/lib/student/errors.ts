import { ApiError, errorMessage } from "@/api/client";

/** Pesan untuk kode error siswa (docs/DESIGN_SYSTEM.md 7). */
export function roomErrorMessage(error: unknown): string {
  if (error instanceof ApiError) {
    if (error.code === "ROOM_UNAVAILABLE") return "Room tidak tersedia";
    if (error.code === "ALREADY_SUBMITTED") return "Kamu sudah mengerjakan ujian ini";
    if (error.code === "SESSION_TAKEN_OVER") return SESSION_TAKEN_OVER_MESSAGE;
  }
  return errorMessage(error);
}

/** docs/DESIGN_SYSTEM.md 7: sesi diambil alih tab/perangkat lain. */
export const SESSION_TAKEN_OVER_MESSAGE = "Ujian dibuka di tempat lain";

export function isSessionTakenOver(error: unknown): boolean {
  return error instanceof ApiError && error.code === "SESSION_TAKEN_OVER";
}

export function isAttemptSubmitted(error: unknown): error is ApiError {
  return error instanceof ApiError && error.code === "ATTEMPT_SUBMITTED";
}
