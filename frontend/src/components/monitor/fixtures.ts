import type { MonitorParticipant, MonitorRoom, MonitorSnapshot } from "@/api/client";

/** Data contoh dashboard pengawas untuk story dan tes (nama fiktif). */
export const SERVER_NOW = "2026-11-22T02:20:00Z";

const minutesFromNow = (m: number) => new Date(Date.parse(SERVER_NOW) + m * 60_000).toISOString();

export const ROOM_A: MonitorRoom = {
  code: "K7M4QX",
  title: "UH 1: Sistem Pencernaan Manusia dan Hewan Ternak",
  status: "active",
  closed_at: null,
  entered_count: 5,
};

export const ROOM_B: MonitorRoom = {
  code: "P3HW9R",
  title: "Kuis IPS Bab 3",
  status: "active",
  closed_at: null,
  entered_count: 2,
};

export const ROOM_B_CLOSED: MonitorRoom = {
  ...ROOM_B,
  status: "closed",
  closed_at: "2026-11-22T02:42:00Z",
};

function person(
  id: number,
  full_name: string,
  class_name: string,
  room_code: string,
  extra: Partial<MonitorParticipant>,
): MonitorParticipant {
  return {
    student_id: `0190a1b2-0000-7000-8000-${String(id).padStart(12, "0")}`,
    full_name,
    class_name,
    room_code,
    status: "not_started",
    started_at: null,
    deadline_at: null,
    submitted_at: null,
    submit_reason: null,
    violation_count: 0,
    last_violation_kind: null,
    last_violation_at: null,
    page_closed_count: 0,
    needs_attention: false,
    max_focus_violations: 2,
    amnesty_count: 0,
    ...extra,
    // Batas bawaan 2: hitungan aktif = total, dan status tetap "Perlu
    // ditegur" (label "Kesempatan terakhir" hanya untuk batas > 2).
    active_violation_count: extra.active_violation_count ?? extra.violation_count ?? 0,
    last_chance: extra.last_chance ?? false,
  };
}

export const PARTICIPANTS: MonitorParticipant[] = [
  person(1, "Salsabila Putri", "8B", "K7M4QX", {
    status: "in_progress",
    started_at: minutesFromNow(-10),
    deadline_at: minutesFromNow(20),
    violation_count: 1,
    last_violation_kind: "window_blur",
    last_violation_at: "2026-11-22T02:14:00Z",
    needs_attention: true,
  }),
  person(2, "Ahmad Fauzi", "8A", "K7M4QX", {
    status: "in_progress",
    started_at: minutesFromNow(-26),
    deadline_at: minutesFromNow(4),
  }),
  person(3, "Bunga Citra Lestari Wulandari", "8A", "K7M4QX", {
    status: "in_progress",
    started_at: minutesFromNow(-5),
    deadline_at: minutesFromNow(25),
    page_closed_count: 1,
  }),
  person(4, "Dimas Prasetyo", "8A", "K7M4QX", {}),
  person(5, "Eka Ramadhani", "8B", "K7M4QX", {
    status: "submitted",
    started_at: minutesFromNow(-20),
    submitted_at: "2026-11-22T02:05:00Z",
    submit_reason: "focus_violation",
    violation_count: 2,
    last_violation_kind: "tab_hidden",
    last_violation_at: "2026-11-22T02:05:00Z",
  }),
  person(6, "Fajar Nugraha", "8B", "K7M4QX", {
    status: "submitted",
    started_at: minutesFromNow(-25),
    submitted_at: "2026-11-22T02:15:00Z",
    submit_reason: "manual",
  }),
  person(7, "Gita Anjani", "9A", "P3HW9R", {
    status: "in_progress",
    started_at: minutesFromNow(-3),
    deadline_at: minutesFromNow(27),
  }),
  person(8, "Hadi Santoso", "9A", "P3HW9R", {}),
];

/** Snapshot setelah room B ditutup guru: yang belum mulai → Tidak mengerjakan. */
export const PARTICIPANTS_B_CLOSED: MonitorParticipant[] = PARTICIPANTS.map((p) => {
  if (p.room_code !== "P3HW9R") return p;
  if (p.status === "in_progress") {
    return {
      ...p,
      status: "submitted",
      deadline_at: null,
      submitted_at: ROOM_B_CLOSED.closed_at,
      submit_reason: "room_closed",
    };
  }
  return { ...p, status: "not_taken" };
});

export const SNAPSHOT: MonitorSnapshot = {
  server_now: SERVER_NOW,
  rooms: [ROOM_A, ROOM_B],
  items: PARTICIPANTS,
};

export const ROOM_TITLES: Record<string, string> = {
  [ROOM_A.code]: ROOM_A.title ?? ROOM_A.code,
  [ROOM_B.code]: ROOM_B.title ?? ROOM_B.code,
};
