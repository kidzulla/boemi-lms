import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { ExportQuestionsDialog, type ExportQuestionsDialogProps } from "./ExportQuestionsDialog";

function setup(props: Partial<ExportQuestionsDialogProps> = {}) {
  const onExport = vi.fn();
  const onOpenChange = vi.fn();
  render(<ExportQuestionsDialog open onOpenChange={onOpenChange} onExport={onExport} {...props} />);
  return { onExport, onOpenChange, user: userEvent.setup() };
}

describe("ExportQuestionsDialog", () => {
  it("exports a one-column PDF with the key by default", async () => {
    const { onExport, user } = setup();
    expect(screen.getByRole("radio", { name: "PDF" })).toBeChecked();
    expect(screen.getByRole("radio", { name: "1 kolom" })).toBeChecked();
    expect(screen.getByRole("switch", { name: "Sertakan kunci jawaban" })).toBeChecked();

    await user.click(screen.getByRole("button", { name: "Ekspor" }));
    expect(onExport).toHaveBeenCalledWith("pdf", { columns: 1, withKey: true });
  });

  it("passes the teacher's choices on", async () => {
    const { onExport, user } = setup();
    await user.click(screen.getByRole("radio", { name: "Word (.docx)" }));
    await user.click(screen.getByRole("radio", { name: "2 kolom" }));
    await user.click(screen.getByRole("switch", { name: "Sertakan kunci jawaban" }));
    expect(screen.getByText("Bisa disunting dulu di Word, WPS, atau Google Docs.")).toBeVisible();
    expect(screen.getByText("Hemat kertas, cocok untuk soal pendek.")).toBeVisible();

    await user.click(screen.getByRole("button", { name: "Ekspor" }));
    expect(onExport).toHaveBeenCalledWith("docx", { columns: 2, withKey: false });
  });

  it("turns PDF off and picks Word when the text is outside the PDF fonts", async () => {
    const { onExport, user } = setup({ pdfBlockedAt: "soal nomor 3, 7" });
    expect(screen.getByRole("alert")).toHaveTextContent(
      "PDF belum mendukung sebagian aksara di soal nomor 3, 7. Pakai format Word (.docx).",
    );
    expect(screen.getByRole("radio", { name: "PDF" })).toBeDisabled();
    expect(screen.getByRole("radio", { name: "Word (.docx)" })).toBeChecked();

    await user.click(screen.getByRole("button", { name: "Ekspor" }));
    expect(onExport).toHaveBeenCalledWith("docx", { columns: 1, withKey: true });
  });

  it("warns about questions without a key only while the key is included", async () => {
    const { user } = setup({ missingKeyCount: 2 });
    const note = "2 soal belum punya kunci jawaban. Di lembar kunci ditulis tanda strip.";
    expect(screen.getByText(note)).toBeVisible();
    await user.click(screen.getByRole("switch", { name: "Sertakan kunci jawaban" }));
    expect(screen.queryByText(note)).not.toBeInTheDocument();
  });

  it("locks every choice while the file is being prepared", () => {
    setup({ busy: true });
    expect(screen.getByRole("button", { name: "Menyiapkan file…" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Batal" })).toBeDisabled();
    expect(screen.getByRole("radio", { name: "PDF" })).toBeDisabled();
    expect(screen.getByRole("switch", { name: "Sertakan kunci jawaban" })).toBeDisabled();
    expect(screen.queryByRole("button", { name: "Tutup" })).not.toBeInTheDocument();
  });

  it("shows why the last export failed and lets the teacher try again", async () => {
    const { onExport, user } = setup({ error: "Soal gagal diekspor. Coba lagi." });
    expect(screen.getByRole("alert")).toHaveTextContent("Soal gagal diekspor. Coba lagi.");
    await user.click(screen.getByRole("button", { name: "Ekspor" }));
    expect(onExport).toHaveBeenCalledTimes(1);
  });

  it("closes on Batal", async () => {
    const { onOpenChange, user } = setup();
    await user.click(screen.getByRole("button", { name: "Batal" }));
    expect(onOpenChange).toHaveBeenCalledWith(false);
  });
});
