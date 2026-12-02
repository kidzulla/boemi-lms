import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { QuestionEditor } from "./question-editor";

describe("QuestionEditor", () => {
  it("requires body text and text-or-image per option before submitting", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn();
    render(<QuestionEditor onSubmit={onSubmit} number={1} total={1} />);

    expect(screen.getByRole("heading", { name: "Soal 1 dari 1" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Simpan soal" }));
    expect(screen.getByText("Teks soal wajib diisi")).toBeVisible();
    expect(screen.getAllByText("Opsi harus berisi teks atau gambar")).toHaveLength(2);
    expect(onSubmit).not.toHaveBeenCalled();
  });

  it("submits the payload with exactly one key and trimmed texts", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn();
    render(<QuestionEditor onSubmit={onSubmit} maxOptions={5} />);

    await user.type(screen.getByLabelText("Teks soal"), "  Hasil 3/4 + 1/2 adalah …  ");
    await user.type(screen.getByLabelText("Opsi A"), "5/4");
    await user.type(screen.getByLabelText("Opsi B"), " 4/6 ");
    await user.click(screen.getByRole("button", { name: "Tambah opsi (maksimal 5)" }));
    await user.type(screen.getByLabelText("Opsi C"), "1");
    // Kunci pindah ke C: radio satu grup, label berubah "Kunci jawaban".
    await user.click(screen.getAllByRole("radio")[2]!);
    const radios = screen.getAllByRole("radio");
    expect(radios[0]).not.toBeChecked();
    expect(radios[2]).toBeChecked();
    expect(screen.getAllByText("Jadikan kunci")).toHaveLength(2);

    await user.click(screen.getByRole("button", { name: "Simpan soal" }));
    await waitFor(() =>
      expect(onSubmit).toHaveBeenCalledWith({
        body: "Hasil 3/4 + 1/2 adalah …",
        image_key: null,
        options: [
          { body: "5/4", image_key: null, is_correct: false },
          { body: "4/6", image_key: null, is_correct: false },
          { body: "1", image_key: null, is_correct: true },
        ],
      }),
    );
  });

  it("enforces the option limits: no delete below 2, no add above maxOptions", async () => {
    const user = userEvent.setup();
    render(<QuestionEditor onSubmit={() => undefined} maxOptions={3} />);
    expect(screen.getByRole("button", { name: "Hapus opsi A" })).toBeDisabled();
    await user.click(screen.getByRole("button", { name: "Tambah opsi (maksimal 3)" }));
    expect(screen.getByRole("button", { name: "Tambah opsi (maksimal 3)" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Hapus opsi C" })).toBeEnabled();
  });

  it("navigates and reorders through callbacks, disabled when missing", async () => {
    const user = userEvent.setup();
    const onNext = vi.fn();
    const onDelete = vi.fn();
    render(
      <QuestionEditor
        onSubmit={() => undefined}
        number={1}
        total={3}
        onNext={onNext}
        onDelete={onDelete}
      />,
    );
    expect(screen.getByRole("button", { name: "Soal sebelumnya" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Naikkan soal" })).toBeDisabled();
    await user.click(screen.getByRole("button", { name: "Soal berikutnya" }));
    await user.click(screen.getByRole("button", { name: "Hapus soal" }));
    expect(onNext).toHaveBeenCalledOnce();
    expect(onDelete).toHaveBeenCalledOnce();
  });

  it("shows server errors per option and locks every control when locked", () => {
    const { rerender } = render(
      <QuestionEditor
        onSubmit={() => undefined}
        serverErrors={{ "options[1].body": "Opsi harus berisi teks atau gambar" }}
      />,
    );
    expect(screen.getByText("Opsi harus berisi teks atau gambar")).toBeVisible();
    rerender(<QuestionEditor onSubmit={() => undefined} locked />);
    expect(screen.getByLabelText("Teks soal")).toBeDisabled();
    expect(screen.getByLabelText("Opsi A")).toBeDisabled();
    expect(screen.getByRole("button", { name: "Simpan soal" })).toBeDisabled();
    expect(screen.queryByRole("button", { name: "Hapus soal" })).not.toBeInTheDocument();
  });
});
