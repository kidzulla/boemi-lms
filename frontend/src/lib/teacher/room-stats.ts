import type { ParticipantStatus, TeacherQuestion } from "@/api/client";

interface ParticipantLike {
  status: ParticipantStatus;
  in_target_class: boolean;
  violation_count: number;
}

export interface ParticipantStats {
  /** Semua peserta (kelas sasaran ∪ yang mengerjakan, ADR-06). */
  total: number;
  submitted: number;
  inProgress: number;
  notStarted: number;
  /** Peserta dari kelas sasaran; sama dengan `total` bila room tanpa kelas sasaran. */
  targetTotal: number;
  /** Yang sudah mengirim di antara peserta kelas sasaran. */
  targetSubmitted: number;
  /** Peserta dari luar kelas sasaran (0 bila room tanpa kelas sasaran). */
  outside: number;
  /** Peserta dengan minimal satu pelanggaran mode fokus. */
  withViolations: number;
}

/**
 * Angka kartu statistik room aktif/ditutup (desain 07, 09): "27 dari 32" untuk
 * kelas sasaran + "+1 siswa di luar kelas sasaran". Tanpa kelas sasaran semua
 * peserta dihitung sebagai satu kelompok (backend menandai semuanya
 * `in_target_class = false`).
 */
export function participantStats(
  rows: readonly ParticipantLike[],
  hasTargets: boolean,
): ParticipantStats {
  const count = (pred: (r: ParticipantLike) => boolean) => rows.filter(pred).length;
  const target = hasTargets ? rows.filter((r) => r.in_target_class) : rows;
  return {
    total: rows.length,
    submitted: count((r) => r.status === "submitted"),
    inProgress: count((r) => r.status === "in_progress"),
    notStarted: count((r) => r.status === "not_started"),
    targetTotal: target.length,
    targetSubmitted: target.filter((r) => r.status === "submitted").length,
    outside: hasTargets ? rows.length - target.length : 0,
    withViolations: count((r) => r.violation_count > 0),
  };
}

/** "+1 siswa di luar kelas sasaran"; kosong bila tidak ada. */
export function outsideCaption(outside: number): string | undefined {
  return outside > 0 ? `+${outside} siswa di luar kelas sasaran` : undefined;
}

const LETTERS = "ABCDE";

/** Huruf kunci jawaban ("B"), atau `null` bila belum ada tepat satu kunci. */
export function keyLetter(q: Pick<TeacherQuestion, "options">): string | null {
  const keys = q.options.flatMap((o, i) => (o.is_correct ? [i] : []));
  if (keys.length !== 1) return null;
  const i = keys[0] ?? 0;
  return LETTERS[i] ?? String(i + 1);
}

export interface Readiness {
  total: number;
  /** Nomor soal (1-based) yang belum punya tepat satu kunci. */
  missingKey: number[];
  ready: boolean;
}

/** Banner kesiapan di Tulis Soal (desain 04, FR-06 sisi klien). */
export function questionReadiness(items: readonly Pick<TeacherQuestion, "options">[]): Readiness {
  const missingKey = items.flatMap((q, i) => (keyLetter(q) === null ? [i + 1] : []));
  return { total: items.length, missingKey, ready: items.length > 0 && missingKey.length === 0 };
}
