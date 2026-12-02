import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { ExamOptionCard } from "./exam-option-card";

describe("ExamOptionCard", () => {
  it("is a radio that reports its state with text, not colour only", async () => {
    const onSelect = vi.fn();
    const { rerender } = render(
      <ExamOptionCard letter="A" body="Dua" state="idle" onSelect={onSelect} />,
    );
    const radio = screen.getByRole("radio", { name: /Dua/ });
    expect(radio).toHaveAttribute("aria-checked", "false");
    await userEvent.click(radio);
    expect(onSelect).toHaveBeenCalledTimes(1);

    rerender(<ExamOptionCard letter="A" body="Dua" state="saving" onSelect={onSelect} />);
    expect(screen.getByRole("radio")).toHaveAttribute("aria-checked", "true");
    expect(screen.getByText("Menyimpan…")).toBeInTheDocument();

    rerender(<ExamOptionCard letter="A" body="Dua" state="failed" onSelect={onSelect} />);
    expect(screen.getByText("Gagal simpan")).toBeInTheDocument();
  });
});
