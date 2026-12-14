import type {
  AiDraft,
  AiGenerateParams,
  AiGenerationResponse,
  AiStatusResponse,
} from "@/api/client";
import type { AiFormValues } from "@/lib/teacher";

/** Data contoh untuk story dan tes layar "Buat soal dengan AI" (ditulis sendiri). */

export const SUBJECTS = [
  "Bahasa Indonesia",
  "Matematika",
  "Ilmu Pengetahuan Alam (IPA)",
  "Ilmu Pengetahuan Sosial (IPS)",
  "Bahasa Inggris",
];

export const aiStatus: AiStatusResponse = {
  available: true,
  remaining_today: 3,
  daily_limit: 5,
  max_questions_per_request: 30,
  quota_resets_at: "2026-11-29T17:00:00Z",
  room_capacity_left: 88,
  active_generation_id: null,
  reviewable_generation_id: null,
  subjects: SUBJECTS,
  suggested_grade: 8,
  suggested_subject: "Matematika",
  figures_available: false,
};

export const params: AiGenerateParams = {
  level: "smp",
  grade: 8,
  subject: "Matematika",
  topic: "Sistem persamaan linear dua variabel: metode substitusi dan eliminasi",
  difficulty: "medium",
  option_count: 4,
  question_count: 3,
  include_figures: false,
};

export const formValues: AiFormValues = {
  grade: 8,
  subject: "Matematika",
  topic: params.topic,
  difficulty: "medium",
  optionCount: 4,
  questionCount: 10,
  includeFigures: false,
};

export const emptyFormValues: AiFormValues = { ...formValues, grade: null, subject: "", topic: "" };

function draft(body: string, options: string[], key: number): AiDraft {
  return {
    body,
    options: options.map((text, index) => ({ body: text, is_correct: index === key })),
  };
}

export const drafts: AiDraft[] = [
  draft("Nilai x yang memenuhi x + y = 7 dan x − y = 3 adalah …", ["2", "3", "5", "7"], 2),
  draft(
    "Harga 2 buku dan 3 pensil Rp13.000, sedangkan harga 1 buku dan 1 pensil Rp5.500. Harga satu buku adalah …",
    ["Rp2.000", "Rp3.500", "Rp4.000", "Rp4.500"],
    1,
  ),
  draft(
    "Himpunan penyelesaian dari 2x + y = 8 dan x − y = 1 adalah …",
    ["(3, 2)", "(2, 3)", "(4, 0)", "(1, 6)"],
    0,
  ),
];

/**
 * Gambar contoh untuk draf bergambar (S20). Di aplikasi gambarnya WebP dari
 * server; di story dan tes cukup data URL kecil yang digambar sendiri.
 */
export const FIGURE_URL = `data:image/svg+xml,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 300"><rect width="400" height="300" fill="white"/><polygon points="70,240 330,240 70,70" fill="none" stroke="black" stroke-width="4"/><text x="200" y="272" font-size="22" text-anchor="middle">8 cm</text><text x="40" y="160" font-size="22" text-anchor="middle">6 cm</text></svg>',
)}`;

export const figureDraftWithoutImage: AiDraft = draft(
  "Perhatikan segitiga siku-siku pada gambar. Panjang sisi miringnya adalah …",
  ["8 cm", "10 cm", "12 cm", "14 cm"],
  1,
);

export const figureDraft: AiDraft = {
  ...figureDraftWithoutImage,
  image_key: "questions/3f1c9a/full.webp",
  image_url: FIGURE_URL,
  image_thumb_url: FIGURE_URL,
};

export const longDraft: AiDraft = draft(
  "Soal panjang. ".repeat(140).trim(),
  ["Opsi panjang. ".repeat(35).trim(), "B", "C", "D"],
  0,
);

export const generation: AiGenerationResponse = {
  id: "0198a000-0000-7000-8000-000000000001",
  status: "succeeded",
  params,
  relevance: {
    verdict: "relevant",
    reason: "Topik sesuai dengan kelas dan mata pelajaran.",
    suggestions: [],
    decided_at: "2026-11-28T16:00:00Z",
  },
  drafts,
  requested_count: 3,
  produced_count: 3,
  discarded_count: 0,
  saved_count: 0,
  drafts_expire_at: "2026-11-29T16:01:00Z",
  created_at: "2026-11-28T16:00:00Z",
  finished_at: "2026-11-28T16:01:00Z",
};

export const waitingGeneration: AiGenerationResponse = {
  ...generation,
  status: "generating",
  drafts: [],
  produced_count: 0,
  finished_at: null,
  drafts_expire_at: null,
  poll_after_ms: 2000,
};

export const partialGeneration: AiGenerationResponse = {
  ...waitingGeneration,
  status: "awaiting_confirmation",
  relevance: {
    verdict: "partial",
    reason: "Metode grafik biasanya dibahas di kelas 9.",
    suggestions: ["SPLDV metode substitusi", "SPLDV metode eliminasi"],
    decided_at: "2026-11-28T16:00:10Z",
  },
};
