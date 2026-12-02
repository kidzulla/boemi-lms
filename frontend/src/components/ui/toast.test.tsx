import "@testing-library/jest-dom/vitest";
import { act, render, screen } from "@testing-library/react";

import { TOAST_DURATION_MS, ToastProvider, useToast, type ToastInput } from "./toast";

function Trigger({ input }: { input: ToastInput }) {
  const { toast } = useToast();
  return (
    <button type="button" onClick={() => toast(input)}>
      Tampilkan
    </button>
  );
}

describe("Toast", () => {
  afterEach(() => vi.useRealTimers());

  it("announces errors as alert and hides itself after the duration", () => {
    vi.useFakeTimers();
    render(
      <ToastProvider>
        <Trigger
          input={{ title: "Tidak bisa terhubung ke server. Coba lagi.", variant: "error" }}
        />
      </ToastProvider>,
    );
    act(() => screen.getByRole("button", { name: "Tampilkan" }).click());
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Gagal: Tidak bisa terhubung ke server. Coba lagi.",
    );
    act(() => vi.advanceTimersByTime(TOAST_DURATION_MS + 10));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("uses status for other variants and closes from the X button", () => {
    render(
      <ToastProvider>
        <Trigger input={{ title: "Kelas 7A ditambahkan", variant: "success" }} />
      </ToastProvider>,
    );
    act(() => screen.getByRole("button", { name: "Tampilkan" }).click());
    expect(screen.getByRole("status")).toHaveTextContent("Berhasil: Kelas 7A ditambahkan");
    act(() => screen.getByRole("button", { name: "Tutup notifikasi" }).click());
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });
});
