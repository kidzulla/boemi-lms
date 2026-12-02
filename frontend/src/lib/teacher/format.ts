import type { ParticipantStatus, RoomItem, RoomStatus, SubmitReason } from "@/api/client";
import { formatCountdown } from "@/lib/student/clock";

const DATE_TIME = new Intl.DateTimeFormat("id-ID", {
  day: "numeric",
  month: "short",
  year: "numeric",
  hour: "2-digit",
  minute: "2-digit",
});

/** "20 Nov 2026, 07.00" dari ISO; string kosong bila tidak valid/null. */
export function formatDateTime(iso: string | null | undefined): string {
  if (!iso) return "";
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? "" : DATE_TIME.format(d);
}

export const ROOM_STATUS_LABEL: Record<RoomStatus, string> = {
  draft: "Draf",
  active: "Aktif",
  closed: "Ditutup",
};

/**
 * "24/32 mengirim" (FR-39): peserta = siswa kelas sasaran + siswa luar kelas
 * yang mengerjakan (ADR-06). Tanpa kelas sasaran: "12 mengirim".
 */
export function formatProgress(p: RoomItem["progress"]): string {
  if (p.expected === null || p.expected === undefined) return `${p.submitted} mengirim`;
  return `${p.submitted}/${p.participants} mengirim`;
}

const SCORE = new Intl.NumberFormat("id-ID", { maximumFractionDigits: 1 });

/** "78,5"; "–" bila belum ada nilai. */
export function formatScore(score: number | null | undefined): string {
  return score === null || score === undefined ? "–" : SCORE.format(score);
}

/** Sisa waktu "mm:ss" dari detik server dikurangi waktu sejak data diambil. */
export function formatRemaining(seconds: number | null | undefined, elapsedMs = 0): string {
  if (seconds === null || seconds === undefined) return "–";
  return formatCountdown(Math.max(0, seconds * 1000 - elapsedMs));
}

/** Label status peserta (docs/TRD.md 13.2). Belum mulai di room Ditutup = Tidak mengerjakan. */
export function participantStatusLabel(status: ParticipantStatus, roomStatus: RoomStatus): string {
  if (status === "not_started")
    return roomStatus === "closed" ? "Tidak mengerjakan" : "Belum mulai";
  return status === "in_progress" ? "Sedang mengerjakan" : "Sudah mengirim";
}

/** Cara submit versi guru, sama dengan kolom rekap .xlsx (FR-33, FR-35). */
export const TEACHER_SUBMIT_REASON_LABEL: Record<SubmitReason, string> = {
  manual: "Dikirim siswa",
  time_up: "Waktu habis",
  focus_violation: "Pelanggaran mode fokus",
  room_closed: "Room ditutup",
};

/** Link penuh room untuk disalin ke siswa (FR-09). */
export function roomLink(link: string, origin: string = window.location.origin): string {
  return `${origin}${link}`;
}

/** "7A, 7B" atau "Semua siswa" bila tanpa kelas sasaran. */
export function formatTargetClasses(classes: { name: string }[]): string {
  return classes.length === 0 ? "Semua siswa" : classes.map((c) => c.name).join(", ");
}

/** "7A, 7B" atau "–" untuk sel tabel / meta (desain 02, 04). */
export function classNames(classes: { name: string }[]): string {
  return classes.length === 0 ? "–" : classes.map((c) => c.name).join(", ");
}

const DATE = new Intl.DateTimeFormat("id-ID", { day: "numeric", month: "short", year: "numeric" });
const TIME_HM = new Intl.DateTimeFormat("id-ID", { hour: "2-digit", minute: "2-digit" });

/** "18 Nov 2026" dari ISO; string kosong bila tidak valid/null. */
export function formatDate(iso: string | null | undefined): string {
  if (!iso) return "";
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? "" : DATE.format(d);
}

/** "08.47" dari ISO atau epoch ms; string kosong bila tidak valid. */
export function formatTime(value: string | number | null | undefined): string {
  if (value === null || value === undefined || value === "") return "";
  const d = new Date(value);
  return Number.isNaN(d.getTime()) ? "" : TIME_HM.format(d);
}

/**
 * Jadwal penanda (FR-02): "18 Nov 2026, 08.00–09.30" bila satu hari,
 * "18 Nov 2026, 08.00 – 19 Nov 2026, 09.30" bila beda hari, "–" bila kosong.
 */
export function formatSchedule(
  start: string | null | undefined,
  end: string | null | undefined,
): string {
  const s = formatDateTime(start);
  const e = formatDateTime(end);
  if (!s && !e) return "–";
  if (!e) return `Mulai ${s}`;
  if (!s) return `Tutup ${e}`;
  if (formatDate(start) === formatDate(end)) return `${s}–${formatTime(end)}`;
  return `${s} – ${e}`;
}

/** Ringkasan pengacakan untuk dialog aktivasi dan detail room (desain 06, 07). */
export function shuffleLabel(room: {
  shuffle_questions: boolean;
  shuffle_options: boolean;
}): string {
  if (room.shuffle_questions && room.shuffle_options) return "Soal dan opsi diacak";
  if (room.shuffle_questions) return "Soal diacak";
  if (room.shuffle_options) return "Opsi diacak";
  return "Tidak diacak";
}

/** Inisial nama untuk avatar: "Sari Wulandari" → "SW". */
export function personInitials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  const letters = parts.length > 1 ? [parts[0], parts[parts.length - 1]] : parts;
  return letters
    .map((p) => p?.[0] ?? "")
    .join("")
    .toUpperCase();
}

/** Asumsi 3 S4: deaktivasi tidak membuka kunci soal (FR-07). */
export const ONCE_ACTIVE_MESSAGE =
  "Room ini pernah aktif, jadi soalnya tetap terkunci. Duplikat room bila ingin mengubah soal.";

/** Batas pelanggaran fokus per room (ADR-19, migrasi 0010). */
export const FOCUS_LIMIT_MIN = 2;
export const FOCUS_LIMIT_MAX = 10;
export const DEFAULT_FOCUS_LIMIT = 2;
