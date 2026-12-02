import "@testing-library/jest-dom/vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { FOCUS_WARNING_MESSAGE, FocusWarning } from "./focus-warning";

describe("FocusWarning", () => {
  it("is an assertive alertdialog with the exact microcopy that must be dismissed", async () => {
    const onClose = vi.fn();
    render(<FocusWarning open onClose={onClose} />);
    const dialog = screen.getByRole("alertdialog");
    expect(dialog).toHaveAttribute("aria-live", "assertive");
    expect(
      screen.getByText(
        "Kamu meninggalkan halaman ujian. Jika terjadi sekali lagi, jawabanmu akan langsung dikirim.",
      ),
    ).toBeInTheDocument();
    expect(FOCUS_WARNING_MESSAGE).toBe(
      "Kamu meninggalkan halaman ujian. Jika terjadi sekali lagi, jawabanmu akan langsung dikirim.",
    );
    expect(screen.queryByRole("button", { name: "Tutup" })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Lanjutkan ujian" }));
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("explains that the report waits for the connection", () => {
    render(<FocusWarning open reporting onClose={() => undefined} />);
    expect(screen.getByRole("status")).toHaveTextContent("Koneksi terputus");
  });
});
