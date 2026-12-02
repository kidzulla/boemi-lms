import "@testing-library/jest-dom/vitest";
import { render, screen } from "@testing-library/react";

import { ExamLockedScreen } from "./exam-locked-screen";

describe("ExamLockedScreen", () => {
  it("announces the standard taken-over message assertively", () => {
    render(<ExamLockedScreen action={<button type="button">Lanjutkan di sini</button>} />);
    const main = screen.getByRole("alert");
    expect(main).toHaveAttribute("aria-live", "assertive");
    expect(screen.getByRole("heading", { name: "Ujian dibuka di tempat lain" })).toBeVisible();
    expect(screen.getByRole("button", { name: "Lanjutkan di sini" })).toBeInTheDocument();
  });
});
