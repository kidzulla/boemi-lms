import "@testing-library/jest-dom/vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import type { ProgressRow } from "@/api/client";
import { FOCUS_WARNING_MESSAGE, FocusWarning } from "@/components/ui/focus-warning";
import { NumberStepper } from "@/components/ui/number-stepper";
import { AmnestyDialog, RaiseFocusLimitDialog } from "./FocusDialogs";
import { ProgressTable } from "./ProgressTable";
import { progressRows } from "./report-fixtures";

/** S15 (ADR-19): batas pelanggaran per room dan amnesti di layar guru & siswa. */

const bodyRows = () => within(screen.getByRole("table")).getAllByRole("row").slice(1);

function row(overrides: Partial<ProgressRow>): ProgressRow {
  return { ...progressRows[1], ...overrides };
}

describe("NumberStepper", () => {
  it("berhenti di batas bawah dan atas", async () => {
    const onChange = vi.fn();
    const { rerender } = render(
      <NumberStepper id="n" label="Batas" value={2} min={2} max={10} onChange={onChange} />,
    );
    expect(screen.getByRole("button", { name: "Kurangi" })).toBeDisabled();
    await userEvent.click(screen.getByRole("button", { name: "Tambah" }));
    expect(onChange).toHaveBeenLastCalledWith(3);

    rerender(
      <NumberStepper id="n" label="Batas" value={10} min={2} max={10} onChange={onChange} />,
    );
    expect(screen.getByRole("button", { name: "Tambah" })).toBeDisabled();
    await userEvent.click(screen.getByRole("button", { name: "Kurangi" }));
    expect(onChange).toHaveBeenLastCalledWith(9);
    expect(screen.getByRole("group", { name: "Batas" })).toHaveTextContent("10");
  });
});

describe("FocusWarning dengan batas room", () => {
  it("menampilkan hitungan terhadap batas untuk peringatan biasa", () => {
    render(<FocusWarning open onClose={() => undefined} count={2} limit={5} />);
    expect(screen.getByText("Pelanggaran 2 dari 5")).toBeInTheDocument();
    expect(screen.getByText("Peringatan mode fokus")).toBeInTheDocument();
    expect(
      screen.getByText(
        "Kamu meninggalkan halaman ujian. Pelanggaran 2 dari 5. Jika mencapai 5, jawabanmu langsung dikirim.",
      ),
    ).toBeInTheDocument();
  });

  it("memakai kalimat PRD untuk peringatan terakhir", () => {
    render(<FocusWarning open onClose={() => undefined} count={4} limit={5} />);
    expect(screen.getByText("Peringatan terakhir")).toBeInTheDocument();
    expect(screen.getByText("Pelanggaran 4 dari 5")).toBeInTheDocument();
    expect(screen.getByText(FOCUS_WARNING_MESSAGE)).toBeInTheDocument();
  });

  it("batas bawaan 2: pelanggaran pertama sudah peringatan terakhir", () => {
    render(<FocusWarning open onClose={() => undefined} />);
    expect(screen.getByText("Peringatan terakhir")).toBeInTheDocument();
    expect(screen.getByText("Pelanggaran 1 dari 2")).toBeInTheDocument();
  });
});

describe("ProgressTable: hitungan dan tombol Amnesti", () => {
  const rows: ProgressRow[] = [
    row({
      student_id: "a",
      full_name: "Aisyah Putri",
      attempt_id: "att-a",
      violation_count: 3,
      active_violation_count: 3,
      can_amnesty: true,
    }),
    row({
      student_id: "c",
      full_name: "Citra Lestari",
      attempt_id: "att-c",
      violation_count: 4,
      active_violation_count: 0,
      amnesty_count: 1,
      can_amnesty: false,
      page_closed_count: 0,
    }),
    row({
      student_id: "b",
      full_name: "Bima Saputra",
      attempt_id: "att-b",
      status: "submitted",
      submit_reason: "focus_violation",
      remaining_seconds: null,
      violation_count: 4,
      active_violation_count: 4,
      can_amnesty: true,
    }),
  ];

  it("menampilkan hitungan aktif terhadap batas, total, dan jumlah amnesti", () => {
    render(
      <ProgressTable
        rows={rows}
        roomStatus="active"
        maxFocusViolations={4}
        onAmnesty={() => undefined}
      />,
    );
    const [aisyah, citra, bima] = bodyRows();
    expect(aisyah).toHaveTextContent("3 dari 4");
    expect(aisyah).toHaveTextContent("Satu lagi, jawaban dikirim");
    expect(citra).toHaveTextContent("0 dari 4");
    expect(citra).toHaveTextContent("Total 4 · Amnesti ×1");
    expect(bima).toHaveTextContent("4 dari 4");
    expect(bima).toHaveTextContent("Terkirim otomatis");
  });

  it("tombol Amnesti hanya untuk siswa yang memenuhi syarat", async () => {
    const onAmnesty = vi.fn();
    render(
      <ProgressTable
        rows={rows}
        roomStatus="active"
        maxFocusViolations={4}
        onAmnesty={onAmnesty}
      />,
    );
    const [aisyah, citra] = bodyRows();
    expect(within(citra).queryByRole("button", { name: /Amnesti/ })).not.toBeInTheDocument();
    await userEvent.click(
      within(aisyah).getByRole("button", { name: "Amnesti untuk Aisyah Putri" }),
    );
    expect(onAmnesty).toHaveBeenCalledWith(expect.objectContaining({ attempt_id: "att-a" }));
  });

  it("tanpa kolom Aksi di room Ditutup atau tanpa handler", () => {
    const { rerender } = render(
      <ProgressTable rows={rows} roomStatus="closed" maxFocusViolations={4} onAmnesty={vi.fn()} />,
    );
    expect(screen.queryByRole("button", { name: /Amnesti/ })).not.toBeInTheDocument();
    rerender(<ProgressTable rows={rows} roomStatus="active" maxFocusViolations={4} />);
    expect(screen.queryByRole("button", { name: /Amnesti/ })).not.toBeInTheDocument();
  });
});

describe("AmnestyDialog", () => {
  it("siswa masih mengerjakan: hitungan kembali 0", async () => {
    const onConfirm = vi.fn();
    render(
      <AmnestyDialog
        open
        onOpenChange={() => undefined}
        row={{ full_name: "Aisyah Putri", status: "in_progress", active_violation_count: 3 }}
        limit={4}
        roomCode="K7M4QX"
        remaining="32:10"
        onConfirm={onConfirm}
      />,
    );
    expect(screen.getByText("Beri amnesti ke Aisyah Putri?")).toBeInTheDocument();
    expect(
      screen.getByText(
        "Hitungan pelanggaran kembali ke 0. Riwayat pelanggaran tetap tercatat di rekap.",
      ),
    ).toBeInTheDocument();
    expect(screen.getByText("3 dari 4")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Beri amnesti" }));
    expect(onConfirm).toHaveBeenCalledOnce();
  });

  it("ujian terkirim karena pelanggaran: dibuka kembali tanpa tambahan waktu", () => {
    render(
      <AmnestyDialog
        open
        onOpenChange={() => undefined}
        row={{ full_name: "Bima Saputra", status: "submitted", active_violation_count: 4 }}
        limit={4}
        roomCode="K7M4QX"
        remaining="31:05"
        onConfirm={() => undefined}
      />,
    );
    expect(
      screen.getByText(
        "Ujian Bima Saputra dibuka kembali dengan jawaban yang sudah tersimpan dan sisa waktu 31:05. Waktu tidak ditambah.",
      ),
    ).toBeInTheDocument();
    expect(screen.getByText("K7M4QX")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Buka kembali ujian" })).toBeInTheDocument();
  });
});

describe("RaiseFocusLimitDialog", () => {
  it("tidak bisa turun di bawah batas sekarang dan mengirim batas baru", async () => {
    const onConfirm = vi.fn();
    render(
      <RaiseFocusLimitDialog
        open
        onOpenChange={() => undefined}
        current={3}
        onConfirm={onConfirm}
      />,
    );
    // Dibuka dengan satu di atas batas sekarang.
    expect(screen.getByRole("button", { name: "Naikkan menjadi 4" })).toBeEnabled();
    await userEvent.click(screen.getByRole("button", { name: "Kurangi" }));
    expect(screen.getByRole("button", { name: "Kurangi" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Naikkan menjadi 3" })).toBeDisabled();
    await userEvent.click(screen.getByRole("button", { name: "Tambah" }));
    await userEvent.click(screen.getByRole("button", { name: "Tambah" }));
    await userEvent.click(screen.getByRole("button", { name: "Naikkan menjadi 5" }));
    expect(onConfirm).toHaveBeenCalledWith(5);
  });

  it("batas sudah maksimum: tidak ada yang bisa dinaikkan", () => {
    render(
      <RaiseFocusLimitDialog
        open
        onOpenChange={() => undefined}
        current={10}
        onConfirm={vi.fn()}
      />,
    );
    expect(screen.getByText("Batas sudah maksimum (10)")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Naikkan menjadi 10" })).toBeDisabled();
  });
});
