import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { Pagination } from "./pagination";

describe("Pagination", () => {
  it("shows the range text and both arrows in the middle", async () => {
    const user = userEvent.setup();
    const onPageChange = vi.fn();
    render(
      <Pagination
        page={2}
        perPage={20}
        total={42}
        itemLabel="guru aktif"
        onPageChange={onPageChange}
      />,
    );
    expect(screen.getByText("Menampilkan 20 dari 42 guru aktif")).toBeInTheDocument();
    const prev = screen.getByRole("button", { name: "Halaman sebelumnya" });
    const next = screen.getByRole("button", { name: "Halaman berikutnya" });
    expect(prev).toBeEnabled();
    expect(next).toBeEnabled();
    await user.click(next);
    expect(onPageChange).toHaveBeenCalledWith(3);
    await user.click(prev);
    expect(onPageChange).toHaveBeenCalledWith(1);
  });

  it("disables the previous arrow on the first page and next on the last", () => {
    const { rerender } = render(
      <Pagination
        page={1}
        perPage={20}
        total={42}
        itemLabel="kelas aktif"
        onPageChange={() => {}}
      />,
    );
    expect(screen.getByRole("button", { name: "Halaman sebelumnya" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Halaman berikutnya" })).toBeEnabled();

    rerender(
      <Pagination
        page={3}
        perPage={20}
        total={42}
        itemLabel="kelas aktif"
        onPageChange={() => {}}
      />,
    );
    expect(screen.getByText("Menampilkan 2 dari 42 kelas aktif")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Halaman berikutnya" })).toBeDisabled();
  });

  it("shows 6 dari 6 on a single page", () => {
    render(
      <Pagination
        page={1}
        perPage={20}
        total={6}
        itemLabel="siswa aktif"
        onPageChange={() => {}}
      />,
    );
    expect(screen.getByText("Menampilkan 6 dari 6 siswa aktif")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Halaman sebelumnya" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Halaman berikutnya" })).toBeDisabled();
  });
});
