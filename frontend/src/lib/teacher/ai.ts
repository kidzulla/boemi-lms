import type {
  AiDifficulty,
  AiDraft,
  AiGenerateParams,
  AiGenerationErrorCode,
  AiStatusResponse,
} from "@/api/client";

/**
 * Buat soal dengan AI di editor soal guru (S19). Microcopy dari
 * docs/DESIGN_SYSTEM.md bagian 7 (PRD AI 8.2 + teks spek desain M2), dipakai
 * persis. Aturan di sini murni; pemanggilan API ada di `ai-queries.ts`.
 */

export const AI_BUTTON_LABEL = "Buat soal dengan AI";
export const AI_FORM_TITLE = "Buat soal dengan AI";
export const AI_SUBMIT_LABEL = "Buat soal";
export const AI_TOPIC_PLACEHOLDER =
  "Contoh: Bab 3 Sistem Persamaan Linear Dua Variabel, metode substitusi dan eliminasi";
export const AI_DATA_NOTE =
  "Hanya kelas, mapel, topik, dan pengaturan soal yang dikirim ke penyedia AI.";
/** Gambar soal (S20, ADR-26): pilihan di form dan kartu draf bergambar. */
export const AI_FIGURES_LABEL = "Sertakan gambar bila perlu";
export const AI_FIGURES_NOTE =
  "Gambar hanya dibuat untuk soal yang memang membutuhkannya, dan hanya pada soal, bukan pada pilihan jawaban.";
export const AI_FIGURE_WARNING = "Periksa gambarnya: ukuran, sudut, dan label bisa keliru.";
export const AI_FIGURE_REMOVE = "Hapus gambar";

export const AI_WAITING_TEXT =
  "Sedang membuat soal… Ini bisa memakan waktu beberapa menit, lebih lama untuk soal yang banyak.";
export const AI_LOCKED_REASON =
  "Editor soal dikunci sampai soal selesai dibuat. Pilih Batalkan untuk kembali mengedit.";
export const AI_RESUMED_TEXT =
  "Permintaan buat soal dengan AI yang kamu mulai sebelumnya masih berjalan. Hasilnya akan tampil di sini.";
export const AI_CANCELLED_TOAST = "Pembuatan soal dibatalkan. Jatah hari ini tidak berkurang.";
export const AI_STEPS = ["Memeriksa topik", "Membuat soal", "Memeriksa format soal"] as const;

export const AI_REVIEW_TITLE = "Tinjau draf soal";
export const AI_REVIEW_REMINDER =
  "Periksa setiap soal dan kunci jawabannya sebelum disimpan. AI bisa keliru.";
export const AI_READY_BODY =
  "Belum ada soal yang masuk ke room. Tinjau dan pilih soal yang ingin disimpan.";
export const AI_MORE_HINT =
  "Butuh soal tambahan? Buat soal lagi dari editor; itu memakai jatah baru.";
export const AI_SAVE_NEED_ONE = "Terima minimal satu soal untuk menyimpan.";
export const AI_SAVE_LOCKED = "Draf tidak bisa disimpan karena room sudah aktif.";
export const AI_ROOM_ACTIVATED =
  "Room ini sudah diaktifkan di tab atau perangkat lain, jadi draf tidak bisa disimpan ke room ini.";
export const AI_LEAVE_TITLE = "Tinggalkan halaman ini?";

export const AI_DAILY_LIMIT = "Batas buat soal dengan AI hari ini sudah tercapai. Coba lagi besok.";
export const AI_MONTHLY_LIMIT =
  "Batas pemakaian AI sekolah bulan ini sudah tercapai. Hubungi admin sekolah.";
export const AI_UNAVAILABLE = "Fitur AI sedang tidak tersedia. Hubungi admin sekolah.";
export const AI_PENDING_HINT = "Terkunci selama soal dibuat";
export const AI_REVIEW_FIRST_HINT = "Tinjau draf yang ada dulu sebelum membuat soal lagi.";

const FAILURE_GENERIC =
  "Soal belum berhasil dibuat. Coba lagi sebentar lagi. Jatah hari ini tidak berkurang.";
const FAILURE_MESSAGES: Partial<Record<AiGenerationErrorCode, string>> = {
  timeout:
    "AI tidak menjawab tepat waktu. Kurangi jumlah soal atau coba lagi sebentar lagi. Jatah hari ini tidak berkurang.",
  invalid_output:
    "Soal dari AI belum sesuai format. Coba lagi sebentar lagi. Jatah hari ini tidak berkurang.",
  output_truncated:
    "Soalnya terlalu banyak untuk sekali buat. Kurangi jumlah soal lalu coba lagi. Jatah hari ini tidak berkurang.",
  config_error:
    "Soal belum bisa dibuat karena pengaturan AI sekolah perlu diperiksa. Hubungi admin sekolah. Jatah hari ini tidak berkurang.",
};

/** Pesan banner untuk permintaan yang berakhir `failed` (7A, 7B). */
export function failureMessage(code: AiGenerationErrorCode | null | undefined): string {
  return (code && FAILURE_MESSAGES[code]) || FAILURE_GENERIC;
}

/**
 * Mencoba lagi tidak membantu bila pengaturan AI sekolah yang bermasalah
 * (key, saldo, atau model): banner tidak menawarkan "Coba lagi".
 */
export function failureRetryable(code: AiGenerationErrorCode | null | undefined): boolean {
  return code !== "config_error";
}

export const DIFFICULTY_OPTIONS: { value: AiDifficulty; label: string }[] = [
  { value: "easy", label: "Mudah" },
  { value: "medium", label: "Sedang" },
  { value: "hard", label: "Sulit" },
];

export const DIFFICULTY_LABEL: Record<AiDifficulty, string> = {
  easy: "Mudah",
  medium: "Sedang",
  hard: "Sulit",
};

export const GRADE_OPTIONS = [7, 8, 9].map((grade) => ({
  value: String(grade),
  label: `Kelas ${grade}`,
}));

export const TOPIC_MIN = 5;
export const TOPIC_MAX = 500;
export const OPTION_COUNT_MIN = 3;
export const OPTION_COUNT_MAX = 5;
/** Batas soal sekali buat bila sekolah belum mengaturnya (server: `QUESTION_LIMIT_DEFAULT`). */
export const QUESTION_LIMIT_DEFAULT = 30;
/** Batas teks soal dan opsi, sama dengan editor soal manual. */
export const DRAFT_BODY_MAX = 2000;
export const DRAFT_OPTION_MAX = 500;
export const DRAFT_OPTIONS_MIN = 2;
export const DRAFT_OPTIONS_MAX = 5;

/** Isian form; kelas dan mapel boleh kosong sebelum guru memilih. */
export interface AiFormValues {
  grade: number | null;
  subject: string;
  topic: string;
  difficulty: AiDifficulty;
  optionCount: number;
  questionCount: number | null;
  /** "Sertakan gambar bila perlu" (S20); hanya dikirim bila sekolah mengizinkannya. */
  includeFigures: boolean;
}

/**
 * Jumlah soal paling banyak untuk satu permintaan di room ini (2D): batas
 * yang diatur sekolah, atau sisa kapasitas room bila itu lebih kecil.
 */
export function maxQuestionCount(capacityLeft: number, questionLimit: number): number {
  return Math.max(0, Math.min(questionLimit, capacityLeft));
}

/** Isian awal: saran server bila ada, Sedang, 4 opsi, 10 soal (atau sisa kapasitas). */
export function initialFormValues(
  status: Pick<
    AiStatusResponse,
    "suggested_grade" | "suggested_subject" | "room_capacity_left" | "max_questions_per_request"
  >,
): AiFormValues {
  return {
    grade: status.suggested_grade ?? null,
    subject: status.suggested_subject ?? "",
    topic: "",
    difficulty: "medium",
    optionCount: 4,
    questionCount: Math.min(
      10,
      maxQuestionCount(status.room_capacity_left, status.max_questions_per_request),
    ),
    includeFigures: false,
  };
}

/** Isian terakhir guru beserta room tempat isian itu dibuat. */
export interface RoomFormValues {
  roomId: string;
  values: AiFormValues;
}

/**
 * Isian saat form dibuka di room `roomId`: isian terakhir guru hanya bila
 * dibuat di room yang sama (Ubah topik, Coba lagi, buka ulang form). Isian
 * dari room lain tidak pernah terbawa; room baru selalu mulai dari mapel dan
 * kelas sasaran room itu (`suggested_subject`, `suggested_grade`).
 */
export function formValuesForRoom(
  roomId: string,
  status: Parameters<typeof initialFormValues>[0],
  last: RoomFormValues | null,
): AiFormValues {
  return last?.roomId === roomId ? last.values : initialFormValues(status);
}

export const FORM_FIELD_ORDER = [
  "grade",
  "subject",
  "topic",
  "option_count",
  "question_count",
] as const;

/** Validasi klien, sama dengan validasi server (`domain::ai::generation`). */
export function validateForm(
  values: AiFormValues,
  subjects: readonly string[],
  capacityLeft: number,
  questionLimit: number,
): Record<string, string> {
  const errors: Record<string, string> = {};
  if (values.grade === null || ![7, 8, 9].includes(values.grade)) errors.grade = "Pilih kelas.";
  if (!subjects.includes(values.subject)) errors.subject = "Pilih mata pelajaran.";
  const topic = normalizeTopic(values.topic);
  const length = [...topic].length;
  if (length < TOPIC_MIN) errors.topic = "Isi bab atau subbab minimal 5 karakter.";
  else if (length > TOPIC_MAX) errors.topic = "Bab atau subbab maksimal 500 karakter.";
  if (values.optionCount < OPTION_COUNT_MIN || values.optionCount > OPTION_COUNT_MAX) {
    errors.option_count = "Isi antara 3 dan 5";
  }
  const max = maxQuestionCount(capacityLeft, questionLimit);
  const count = values.questionCount;
  if (count === null || !Number.isInteger(count) || count < 1 || count > max) {
    errors.question_count = max < 1 ? "Room ini sudah penuh." : `Isi antara 1 dan ${max}`;
  }
  return errors;
}

export function normalizeTopic(topic: string): string {
  return topic.trim().split(/\s+/).join(" ");
}

/** Body `POST …/ai-generations`; panggil hanya setelah `validateForm` kosong. */
export function toGenerateParams(values: AiFormValues): AiGenerateParams {
  return {
    level: "smp",
    grade: values.grade ?? 0,
    subject: values.subject,
    topic: normalizeTopic(values.topic),
    difficulty: values.difficulty,
    option_count: values.optionCount,
    question_count: values.questionCount ?? 0,
    include_figures: values.includeFigures,
  };
}

/** Isian form dari parameter permintaan yang sudah ada (Ubah topik, Coba lagi). */
export function formValuesFromParams(params: AiGenerateParams): AiFormValues {
  return {
    grade: params.grade,
    subject: params.subject,
    topic: params.topic,
    difficulty: params.difficulty,
    optionCount: params.option_count,
    questionCount: params.question_count,
    includeFigures: params.include_figures ?? false,
  };
}

/** "Matematika · Kelas 8 · Sedang · 10 soal · 4 opsi" (kartu menunggu, kartu draf siap). */
export function requestSummary(params: AiGenerateParams): string {
  return [
    params.subject,
    `Kelas ${params.grade}`,
    DIFFICULTY_LABEL[params.difficulty],
    `${params.question_count} soal`,
    `${params.option_count} opsi`,
  ].join(" · ");
}

export type AiButtonState = "hidden" | "on" | "quota" | "full" | "monthly" | "pending" | "review";

/**
 * Keadaan tombol "Buat soal dengan AI" (frame 1A–1D, 9B). Tombol hanya tampil
 * di room Draf yang soalnya masih bisa diubah dan saat fitur Aktif; batas
 * bulanan menampilkan tombol nonaktif dengan alasannya.
 */
export function aiButtonState(input: {
  editable: boolean;
  status: AiStatusResponse | undefined;
  waiting: boolean;
  reviewable: boolean;
}): AiButtonState {
  const { status } = input;
  if (!input.editable || !status) return "hidden";
  if (input.waiting) return "pending";
  if (input.reviewable) return "review";
  if (!status.available)
    return status.unavailable_reason === "monthly_limit" ? "monthly" : "hidden";
  if (status.room_capacity_left <= 0) return "full";
  if (status.remaining_today <= 0) return "quota";
  return "on";
}

const HOUR_MINUTE = new Intl.DateTimeFormat("id-ID", { hour: "2-digit", minute: "2-digit" });
const DAY_MONTH = new Intl.DateTimeFormat("id-ID", { day: "numeric", month: "long" });
const DAY_MONTH_TIME = new Intl.DateTimeFormat("id-ID", {
  day: "numeric",
  month: "short",
  hour: "2-digit",
  minute: "2-digit",
});

function parse(iso: string | null | undefined): Date | null {
  if (!iso) return null;
  const date = new Date(iso);
  return Number.isNaN(date.getTime()) ? null : date;
}

/** "Jatah pulih pukul 00.00." dari `quota_resets_at` / `resets_at`. */
export function quotaResetText(iso: string | null | undefined): string {
  const date = parse(iso);
  return date ? `Jatah pulih pukul ${HOUR_MINUTE.format(date)}.` : "";
}

/** "Bisa dipakai lagi mulai 1 Desember." dari `resets_at` batas bulanan. */
export function monthlyResetText(iso: string | null | undefined): string {
  const date = parse(iso);
  return date ? `Bisa dipakai lagi mulai ${DAY_MONTH.format(date)}.` : "";
}

/** "29 Nov, 23.24" untuk batas waktu draf (K8). */
export function draftExpiryText(iso: string | null | undefined): string {
  const date = parse(iso);
  return date ? DAY_MONTH_TIME.format(date) : "";
}

/** Keterangan kecil di bawah tombol AI (D3). */
export function aiButtonHint(
  state: AiButtonState,
  status: AiStatusResponse | undefined,
  maxQuestions: number,
): string {
  switch (state) {
    case "on":
      return status ? `Sisa ${status.remaining_today} dari ${status.daily_limit} hari ini` : "";
    case "quota":
      return [AI_DAILY_LIMIT, quotaResetText(status?.quota_resets_at)].filter(Boolean).join(" ");
    case "full":
      return `Room ini sudah berisi ${maxQuestions} soal.`;
    case "monthly":
      return AI_MONTHLY_LIMIT;
    case "pending":
      return AI_PENDING_HINT;
    case "review":
      return AI_REVIEW_FIRST_HINT;
    default:
      return "";
  }
}

// ---------- Layar tinjauan ----------

export type DraftDecision = "undecided" | "accepted" | "modified" | "discarded";

export interface ReviewItem {
  /** Kunci stabil kartu: urutan draf dari server. */
  key: number;
  draft: AiDraft;
  decision: DraftDecision;
}

/** "Gambar draf 3": teks alternatif gambar di kartu draf. */
export function figureAlt(number: number): string {
  return `Gambar draf ${number}`;
}

/** Draf tanpa gambarnya ("Hapus gambar"): soalnya tetap, kuncinya tidak ikut disimpan. */
export function withoutImage(draft: AiDraft): AiDraft {
  return { body: draft.body, options: draft.options };
}

export function toReviewItems(drafts: readonly AiDraft[]): ReviewItem[] {
  return drafts.map((draft, key) => ({ key, draft, decision: "undecided" }));
}

/** Draf Diterima dan Diubah ikut disimpan; Belum diputuskan dan Dibuang tidak (D9). */
export function isSaved(decision: DraftDecision): boolean {
  return decision === "accepted" || decision === "modified";
}

export function reviewCounts(items: readonly ReviewItem[]) {
  const accepted = items.filter((item) => isSaved(item.decision)).length;
  const discarded = items.filter((item) => item.decision === "discarded").length;
  return { accepted, discarded, undecided: items.length - accepted - discarded };
}

/** "3 diterima · 6 belum diputuskan · 1 dibuang". */
export function reviewSummary(items: readonly ReviewItem[]): string {
  const { accepted, undecided, discarded } = reviewCounts(items);
  return `${accepted} diterima · ${undecided} belum diputuskan · ${discarded} dibuang`;
}

/** Terima semua hanya mengenai yang belum diputuskan (D9). */
export function acceptAll(items: readonly ReviewItem[]): ReviewItem[] {
  return items.map((item) =>
    item.decision === "undecided" ? { ...item, decision: "accepted" } : item,
  );
}

/** Validasi mode Ubah, sama dengan soal manual: teks wajib, 2–5 opsi berisi, tepat satu kunci. */
export function validateDraft(draft: AiDraft): Record<string, string> {
  const errors: Record<string, string> = {};
  const body = draft.body.trim();
  if (!body) errors.body = "Teks soal wajib diisi";
  else if ([...body].length > DRAFT_BODY_MAX) errors.body = `Maksimal ${DRAFT_BODY_MAX} karakter`;
  if (draft.options.length < DRAFT_OPTIONS_MIN || draft.options.length > DRAFT_OPTIONS_MAX) {
    errors.options = `Soal harus punya ${DRAFT_OPTIONS_MIN}–${DRAFT_OPTIONS_MAX} opsi jawaban`;
  }
  draft.options.forEach((option, index) => {
    const text = option.body.trim();
    if (!text) errors[`options[${index}].body`] = "Opsi harus berisi teks";
    else if ([...text].length > DRAFT_OPTION_MAX) {
      errors[`options[${index}].body`] = `Maksimal ${DRAFT_OPTION_MAX} karakter`;
    }
  });
  if (draft.options.filter((option) => option.is_correct).length !== 1 && !errors.options) {
    errors.options = "Tandai tepat satu kunci jawaban";
  }
  return errors;
}

/** "Soal 13–15" atau "soal 13" untuk keterangan bar simpan. */
export function savedRange(start: number, count: number): string {
  return count <= 1 ? `soal ${start}` : `soal ${start}–${start + count - 1}`;
}
