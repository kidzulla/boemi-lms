import type { MeResponse, PreviewResponse, RoomItem, TeacherAssignment } from "@/api/client";

/** Data contoh story area guru (nama fiktif). */
export const storyTeacher: MeResponse = {
  id: "00000000-0000-7000-8000-000000000002",
  username: "sari.wulandari",
  full_name: "Sari Wulandari",
  role: "teacher",
  school: { name: "SMP Nusantara Bandung" },
};

export const storyAssignments: TeacherAssignment[] = [
  {
    subject: { id: "s-ipa", name: "IPA" },
    classes: ["7B", "8A", "8B"].map((name) => ({
      id: `c-${name}`,
      name,
      academic_year: "2026/2027",
    })),
  },
  {
    subject: { id: "s-inf", name: "Informatika" },
    classes: ["7A", "7B", "7C"].map((name) => ({
      id: `c-inf-${name}`,
      name,
      academic_year: "2026/2027",
    })),
  },
];

const cls = (name: string) => ({ id: `c-${name}`, name, academic_year: "2026/2027" });

/** Room contoh; status dan angka bisa ditimpa per story. */
export function storyRoom(overrides: Partial<RoomItem> = {}): RoomItem {
  return {
    id: "r-1",
    code: "K7M4QX",
    link: "/r/K7M4QX",
    title: "Kuis Sistem Pencernaan",
    opening_text:
      "Kuis ini menguji pemahaman tentang organ dan proses pencernaan pada manusia (Bab 4). Baca setiap soal dengan teliti. Selamat mengerjakan.",
    subject: { id: "s-ipa", name: "IPA" },
    target_classes: [cls("8B")],
    status: "active",
    start_label_at: "2026-11-18T01:00:00Z",
    end_label_at: "2026-11-18T02:30:00Z",
    duration_minutes: 40,
    shuffle_questions: true,
    shuffle_options: true,
    max_focus_violations: 2,
    question_count: 10,
    questions_editable: false,
    locked_at: "2026-11-18T01:02:00Z",
    activated_at: "2026-11-18T01:02:00Z",
    closed_at: null,
    created_at: "2026-11-16T03:00:00Z",
    updated_at: "2026-11-18T01:02:00Z",
    progress: { started: 31, submitted: 27, expected: 32, participants: 33 },
    average_score: 79,
    ...overrides,
  };
}

/** Isi tabel Daftar Room (desain 02). */
export const storyRooms: RoomItem[] = [
  storyRoom(),
  storyRoom({
    id: "r-2",
    code: "R3WP8T",
    title: "PTS Informatika Semester 1",
    subject: { id: "s-inf", name: "Informatika" },
    target_classes: [cls("7A"), cls("7B")],
    status: "draft",
    question_count: 12,
    questions_editable: true,
    activated_at: null,
    locked_at: null,
    start_label_at: "2026-11-25T01:00:00Z",
    progress: { started: 0, submitted: 0, expected: 64, participants: 64 },
    average_score: null,
  }),
  storyRoom({
    id: "r-3",
    code: "H9DZ2C",
    title: "Kuis Ekosistem",
    target_classes: [],
    status: "draft",
    question_count: 4,
    questions_editable: true,
    start_label_at: null,
    progress: { started: 0, submitted: 0, expected: null, participants: 0 },
    average_score: null,
  }),
  storyRoom({
    id: "r-4",
    code: "P2XA6N",
    title: "UH Bab 3 Gaya dan Gerak",
    target_classes: [cls("8A")],
    status: "closed",
    closed_at: "2026-11-11T02:00:00Z",
    start_label_at: "2026-11-11T01:00:00Z",
    progress: { started: 31, submitted: 31, expected: 32, participants: 32 },
    average_score: 81,
  }),
];

export const storyPreview: PreviewResponse = {
  room: {
    id: "r-1",
    title: "Kuis Sistem Pencernaan",
    subject: { id: "s-ipa", name: "IPA" },
    opening_text: storyRoom().opening_text,
    target_classes: [cls("8B")],
    start_label_at: "2026-11-18T01:00:00Z",
    end_label_at: "2026-11-18T02:30:00Z",
    duration_minutes: 40,
    question_count: 3,
    shuffle_questions: true,
    shuffle_options: true,
    max_focus_violations: 2,
  },
  questions: [
    [
      "Organ yang menghasilkan enzim amilase pertama kali adalah…",
      ["Mulut", "Lambung", "Usus halus"],
    ],
    [
      "Pencernaan mekanik pertama kali terjadi di…",
      ["Mulut", "Kerongkongan", "Lambung", "Usus besar"],
    ],
    [
      "Organ yang berfungsi menyerap sari-sari makanan ke dalam darah adalah…",
      ["Lambung", "Usus halus", "Usus besar", "Kerongkongan", "Hati"],
    ],
  ].map(([body, options], i) => ({
    id: `pq-${i}`,
    number: i + 1,
    body: body as string,
    image_url: null,
    options: (options as string[]).map((o, j) => ({
      id: `pq-${i}-${j}`,
      body: o,
      image_url: null,
    })),
  })),
};
