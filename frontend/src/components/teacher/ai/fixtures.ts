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
};

export const params: AiGenerateParams = {
  level: "smp",
  grade: 8,
  subject: "Matematika",
  topic: "Sistem persamaan linear dua variabel: metode substitusi dan eliminasi",
  difficulty: "medium",
  option_count: 4,
  question_count: 3,
};

export const formValues: AiFormValues = {
  grade: 8,
  subject: "Matematika",
  topic: params.topic,
  difficulty: "medium",
  optionCount: 4,
  questionCount: 10,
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
