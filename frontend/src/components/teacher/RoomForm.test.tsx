import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import type { TeacherAssignment } from "@/api/client";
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

describe("RoomForm", () => {
  it("requires a title and validates the duration range", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn();
    render(<RoomForm assignments={assignments} onSubmit={onSubmit} />);

    await user.clear(screen.getByLabelText("Durasi (menit)"));
    await user.type(screen.getByLabelText("Durasi (menit)"), "300");
    await user.click(screen.getByRole("button", { name: "Simpan dan tulis soal" }));
    expect(screen.getByText("Wajib diisi")).toBeVisible();
    expect(screen.getByText("Durasi 5–240 menit")).toBeVisible();
    expect(onSubmit).not.toHaveBeenCalled();
    expect(screen.getByLabelText("Nama ujian")).toHaveFocus();
  });

  it("picks target classes of the selected subject in the popover and submits the payload", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn();
    render(<RoomForm assignments={assignments} onSubmit={onSubmit} />);

    await user.click(screen.getByRole("button", { name: /Kelas sasaran/ }));
    const list = screen.getByRole("listbox", { name: "Kelas sasaran (opsional)" });
    expect(list).toHaveTextContent("7A");
    expect(list).not.toHaveTextContent("8A");
    await user.type(screen.getByRole("searchbox", { name: "Cari kelas" }), "7b");
    expect(list).not.toHaveTextContent("7A");
    await user.click(screen.getByRole("checkbox", { name: /7B/ }));
    await user.click(screen.getByRole("button", { name: "Selesai" }));
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();

    await user.type(screen.getByLabelText("Nama ujian"), " Ulangan Harian 1 ");
    await user.type(screen.getByLabelText("Pembukaan"), "  Selamat mengerjakan. ");
    expect(screen.getByText("23 / 1.000 karakter")).toBeInTheDocument();
    await user.click(screen.getByRole("switch", { name: /Acak urutan soal/ }));
    await user.click(screen.getByRole("button", { name: "Simpan dan tulis soal" }));

    await waitFor(() =>
      expect(onSubmit).toHaveBeenCalledWith({
        title: "Ulangan Harian 1",
        subject_id: "s-mtk",
        target_class_ids: ["c-7b"],
        start_label_at: null,
        end_label_at: null,
        duration_minutes: 60,
        opening_text: "Selamat mengerjakan.",
        shuffle_questions: true,
        shuffle_options: false,
        max_focus_violations: 2,
      }),
    );
  });

  it("sets the schedule from the range picker and rejects a closing time before the start", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn();
    render(<RoomForm assignments={assignments} onSubmit={onSubmit} />);

    await user.click(screen.getByRole("button", { name: /Jadwal mulai – tutup/ }));
    const dialog = screen.getByRole("dialog", { name: "Pilih rentang tanggal dan jam" });
    expect(dialog).toBeInTheDocument();
    // Lompat ke bulan depan supaya tanggal 10 tidak pernah di masa lalu.
    await user.click(screen.getByRole("button", { name: "Bulan berikutnya" }));
    const day10 = screen.getAllByRole("button", { name: /^10 / })[0]!;
    await user.click(day10);
    await user.click(day10);
    await user.selectOptions(screen.getByLabelText(/Jam mulai/), "09.00");
    await user.selectOptions(screen.getByLabelText(/Jam tutup/), "08.00");
    expect(screen.getByText("Jam tutup harus setelah jam mulai.")).toBeVisible();
    expect(screen.getByRole("button", { name: "Terapkan" })).toBeDisabled();
    await user.selectOptions(screen.getByLabelText(/Jam tutup/), "10.30");
    await user.click(screen.getByRole("button", { name: "Terapkan" }));
    expect(screen.getByRole("button", { name: /Jadwal mulai – tutup/ })).toHaveTextContent(
      "09.00 – 10.30",
    );

    await user.type(screen.getByLabelText("Nama ujian"), "UH");
    await user.click(screen.getByRole("button", { name: "Simpan dan tulis soal" }));
    await waitFor(() => expect(onSubmit).toHaveBeenCalled());
    const body = onSubmit.mock.calls[0]![0];
    expect(new Date(body.start_label_at).getHours()).toBe(9);
    expect(new Date(body.end_label_at).getHours()).toBe(10);
  });

  it("disables submit and explains when the teacher has no assignment", () => {
    render(<RoomForm assignments={[]} onSubmit={() => undefined} />);
    expect(screen.getByText("Belum ada mata pelajaran yang kamu ampu")).toBeVisible();
    expect(screen.getByRole("button", { name: "Simpan dan tulis soal" })).toBeDisabled();
  });
});
