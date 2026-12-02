import type { HistoryStatus, StudentHistoryItem, SubmitReason } from "@/api/client";

export { formatDateTime } from "@/lib/teacher/format";

/** Cara submit untuk halaman selesai (FR-27) dan riwayat (S7). */
export const SUBMIT_REASON_LABEL: Record<SubmitReason, string> = {
  manual: "Dikirim siswa",
  time_up: "Waktu habis",
  focus_violation: "Pelanggaran fokus",
  room_closed: "Room ditutup",
};

export function isSubmitReason(value: unknown): value is SubmitReason {
  return typeof value === "string" && value in SUBMIT_REASON_LABEL;
}

/** Label status riwayat (docs/TRD.md 13.2). */
export const HISTORY_STATUS_LABEL: Record<HistoryStatus, string> = {
  waiting_result: "Menunggu hasil",
  score_available: "Nilai tersedia",
  not_taken: "Tidak mengerjakan",
};

export type HistoryFilter = "all" | HistoryStatus;

/** Chip filter riwayat (FR-37): Semua, Nilai tersedia, Menunggu hasil, Tidak mengerjakan. */
export const HISTORY_FILTER_OPTIONS: { value: HistoryFilter; label: string }[] = [
  { value: "all", label: "Semua" },
  { value: "score_available", label: HISTORY_STATUS_LABEL.score_available },
  { value: "waiting_result", label: HISTORY_STATUS_LABEL.waiting_result },
  { value: "not_taken", label: HISTORY_STATUS_LABEL.not_taken },
];

export function isHistoryFilter(value: unknown): value is HistoryFilter {
  return value === "all" || (typeof value === "string" && value in HISTORY_STATUS_LABEL);
}

const HISTORY_DATE = new Intl.DateTimeFormat("id-ID", {
  day: "numeric",
  month: "short",
  year: "numeric",
});

/** "20 Nov 2026" dari ISO; string kosong bila tidak valid/null. */
export function formatHistoryDate(iso: string | null | undefined): string {
  if (!iso) return "";
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? "" : HISTORY_DATE.format(d);
}

/** Tanggal dikerjakan untuk baris riwayat (FR-36): kirim ?? mulai; "–" bila tidak mengerjakan. */
export function historyTakenDate(result: StudentHistoryItem["result"]): string {
  if (result.status === "not_taken") return "–";
  return formatHistoryDate(result.submitted_at ?? result.started_at) || "–";
}

/** "Matematika · Budi Santoso · 17 Nov 2026" untuk baris riwayat dan dialog Menunggu hasil. */
export function historyCaption(item: StudentHistoryItem): string {
  return `${item.subject.name} · ${item.teacher_name} · ${historyTakenDate(item.result)}`;
}
