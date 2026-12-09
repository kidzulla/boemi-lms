import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { AiStatusResponse, RoomItem } from "@/api/client";
import { aiKeys, formValuesForRoom, initialFormValues } from "@/lib/teacher";

import { useAiAssist } from "./AiAssist";
import { aiStatus, formValues } from "./fixtures";

const SUBJECTS = ["Matematika", "Informatika", "Bahasa Inggris"];

function room(id: string, title: string, subject: string, classes: string[]): RoomItem {
  return {
    id,
    code: "AB7XY2",
    link: "/r/AB7XY2",
    title,
    subject: { id: `s-${id}`, name: subject },
    target_classes: classes.map((name) => ({
      id: `c-${id}-${name}`,
      name,
      academic_year: "2026/2027",
    })),
    status: "draft",
    duration_minutes: 60,
    shuffle_questions: false,
    shuffle_options: false,
    max_focus_violations: 2,
    question_count: 0,
    questions_editable: true,
    created_at: "2026-12-01T00:00:00Z",
    updated_at: "2026-12-01T00:00:00Z",
    progress: { started: 0, submitted: 0, expected: 0, participants: 0 },
  };
}

const mathRoom = room("room-mtk", "Ulangan Matematika Kelas 7", "Matematika", ["7A"]);
const infoRoom = room("room-inf", "Quiz Informatika Kelas 8", "Informatika", ["IX A"]);

const statusFor = (subject: string, grade: number): AiStatusResponse => ({
  ...aiStatus,
  subjects: SUBJECTS,
  suggested_subject: subject,
  suggested_grade: grade,
});

function Harness({ room }: { room: RoomItem }) {
  const ai = useAiAssist({
    room,
    editable: true,
    maxQuestions: 100,
    beforeOpen: () => Promise.resolve(true),
    onReview: () => undefined,
  });
  return (
    <>
      {ai.button}
      {ai.dialogs}
    </>
  );
}

function setup() {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, staleTime: Infinity } },
  });
  client.setQueryData(aiKeys.status(mathRoom.id), statusFor("Matematika", 7));
  client.setQueryData(aiKeys.status(infoRoom.id), statusFor("Informatika", 9));
  const ui = (r: RoomItem) => (
    <QueryClientProvider client={client}>
      <Harness room={r} />
    </QueryClientProvider>
  );
  const view = render(ui(mathRoom));
  return { rerender: (r: RoomItem) => view.rerender(ui(r)) };
}

async function openForm() {
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: /Buat soal dengan AI/ }));
  return { user, dialog: await screen.findByRole("dialog") };
}

describe("isian bawaan Buat soal dengan AI per room", () => {
  beforeEach(() => {
    // Status sudah ada di cache; tidak ada permintaan jaringan yang ditunggu.
    vi.stubGlobal(
      "fetch",
      vi.fn(() => new Promise<Response>(() => undefined)),
    );
  });
  afterEach(() => vi.unstubAllGlobals());

  it("memakai isian terakhir hanya di room tempat isian itu dibuat", () => {
    const last = { roomId: mathRoom.id, values: { ...formValues, grade: 7 } };
    const status = statusFor("Informatika", 9);
    expect(formValuesForRoom(mathRoom.id, status, last)).toBe(last.values);
    expect(formValuesForRoom(infoRoom.id, status, last)).toEqual(initialFormValues(status));
    expect(formValuesForRoom(infoRoom.id, status, null)).toMatchObject({
      subject: "Informatika",
      grade: 9,
      topic: "",
    });
  });

  it("mengisi mapel dan kelas dari room yang dibuka, bukan dari room sebelumnya", async () => {
    const { rerender } = setup();

    const first = await openForm();
    expect(
      within(first.dialog).getByRole("combobox", { name: /Mata pelajaran/ }),
    ).toHaveTextContent("Matematika");
    expect(within(first.dialog).getByRole("combobox", { name: /Kelas/ })).toHaveTextContent(
      "Kelas 7",
    );
    await first.user.keyboard("{Escape}");

    // Guru pindah ke room lain tanpa halaman editor dilepas (hanya `$id` berubah).
    rerender(infoRoom);
    const second = await openForm();
    expect(
      within(second.dialog).getByRole("combobox", { name: /Mata pelajaran/ }),
    ).toHaveTextContent("Informatika");
    expect(within(second.dialog).getByRole("combobox", { name: /Kelas/ })).toHaveTextContent(
      "Kelas 9",
    );
  });
});
