import type { Meta, StoryObj } from "@storybook/react-vite";

import type { RoomItem, TeacherAssignment } from "@/api/client";
import { RoomForm } from "./RoomForm";

const assignments: TeacherAssignment[] = [
  {
    subject: { id: "s-mtk", name: "Matematika" },
    classes: [
      { id: "c-7a", name: "7A", academic_year: "2026/2027" },
      { id: "c-7b", name: "7B", academic_year: "2026/2027" },
    ],
  },
  {
    subject: { id: "s-ipa", name: "IPA" },
    classes: [{ id: "c-8a", name: "8A", academic_year: "2026/2027" }],
  },
];

const room: RoomItem = {
  id: "r1",
  code: "AB7XY2",
  link: "/r/AB7XY2",
  title: "Ulangan Harian 1",
  subject: { id: "s-mtk", name: "Matematika" },
  target_classes: [{ id: "c-7a", name: "7A", academic_year: "2026/2027" }],
  status: "draft",
  start_label_at: "2026-11-20T00:00:00Z",
  end_label_at: "2026-11-20T02:00:00Z",
  duration_minutes: 90,
  shuffle_questions: true,
  shuffle_options: false,
  max_focus_violations: 4,
  question_count: 5,
  questions_editable: true,
  created_at: "2026-11-17T00:00:00Z",
  updated_at: "2026-11-17T00:00:00Z",
  progress: { started: 0, submitted: 0, expected: 30, participants: 30 },
  opening_text: "Baca setiap soal dengan teliti. Selamat mengerjakan.",
};

const meta = {
  title: "Teacher/RoomForm",
  component: RoomForm,
  args: { assignments, onSubmit: () => undefined, onCancel: () => undefined },
} satisfies Meta<typeof RoomForm>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Create: Story = {};
export const Edit: Story = { args: { initial: room } };
export const Submitting: Story = { args: { initial: room, submitting: true } };
export const ServerErrors: Story = {
  args: {
    initial: room,
    serverErrors: { target_class_ids: "Pilih kelas yang kamu ampu untuk mata pelajaran ini." },
  },
};
export const NoAssignments: Story = { args: { assignments: [] } };
export const OpeningTooLong: Story = {
  args: { initial: room, serverErrors: { opening_text: "Maksimal 1.000 karakter" } },
};
export const ScheduleError: Story = {
  args: { initial: room, serverErrors: { end_label_at: "Waktu tutup harus setelah waktu mulai" } },
};
