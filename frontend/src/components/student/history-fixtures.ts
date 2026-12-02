import type { StudentHistoryDetail, StudentHistoryItem } from "@/api/client";

const subject = { id: "00000000-0000-7000-8000-00000000a001", name: "Matematika" };

/** Contoh baris riwayat untuk story dan tes (ketiga status). */
export const SCORED_ITEM: StudentHistoryItem = {
  room_id: "00000000-0000-7000-8000-000000000101",
  code: "AB7XY2",
  title: "Ulangan Harian 2 Matematika",
  subject,
  teacher_name: "Budi Santoso",
  closed_at: "2026-11-17T09:00:00Z",
  result: {
    status: "score_available",
    score: 80,
    correct_count: 8,
    total_questions: 10,
    started_at: "2026-11-17T07:00:00Z",
    submitted_at: "2026-11-17T07:42:00Z",
    submit_reason: "manual",
  },
};

export const WAITING_ITEM: StudentHistoryItem = {
  room_id: "00000000-0000-7000-8000-000000000102",
  code: "J5SQTA",
  title: "Penilaian Tengah Semester Matematika",
  subject,
  teacher_name: "Budi Santoso",
  closed_at: null,
  result: {
    status: "waiting_result",
    started_at: "2026-11-18T01:00:00Z",
    submitted_at: "2026-11-18T01:50:00Z",
    in_progress: false,
  },
};

export const IN_PROGRESS_ITEM: StudentHistoryItem = {
  ...WAITING_ITEM,
  room_id: "00000000-0000-7000-8000-000000000103",
  code: "HRDKHT",
  title: "Kuis Pecahan",
  result: {
    status: "waiting_result",
    started_at: "2026-11-18T02:00:00Z",
    submitted_at: null,
    in_progress: true,
  },
};

export const NOT_TAKEN_ITEM: StudentHistoryItem = {
  room_id: "00000000-0000-7000-8000-000000000104",
  code: "QWERTY",
  title: "Ulangan Harian 2 IPA",
  subject: { id: "00000000-0000-7000-8000-00000000a002", name: "IPA" },
  teacher_name: "Sari Dewi",
  closed_at: "2026-11-16T09:00:00Z",
  result: { status: "not_taken" },
};

export const HISTORY_ITEMS: StudentHistoryItem[] = [
  IN_PROGRESS_ITEM,
  WAITING_ITEM,
  SCORED_ITEM,
  NOT_TAKEN_ITEM,
];

function detailOf(item: StudentHistoryItem): StudentHistoryDetail {
  return {
    room_id: item.room_id,
    code: item.code,
    title: item.title,
    subject: item.subject,
    teacher_name: item.teacher_name,
    question_count: 10,
    duration_minutes: 60,
    closed_at: item.closed_at,
    result: item.result,
    server_now: "2026-11-18T03:00:00Z",
  };
}

export const SCORED_DETAIL = detailOf(SCORED_ITEM);
export const WAITING_DETAIL = detailOf(WAITING_ITEM);
export const IN_PROGRESS_DETAIL = detailOf(IN_PROGRESS_ITEM);
export const NOT_TAKEN_DETAIL = detailOf(NOT_TAKEN_ITEM);
