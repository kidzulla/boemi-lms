import "@testing-library/jest-dom/vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  LiteConfirmDialog,
} from "./lite-dialog";

describe("LiteDialog", () => {
  it("names the dialog from its title and closes from X and Escape", async () => {
    const onOpenChange = vi.fn();
    render(
      <Dialog open onOpenChange={onOpenChange}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Nomor soal</DialogTitle>
            <DialogDescription>Pilih nomor</DialogDescription>
          </DialogHeader>
        </DialogContent>
      </Dialog>,
    );
    const dialog = screen.getByRole("dialog", { name: "Nomor soal" });
    expect(dialog).toHaveAccessibleDescription("Pilih nomor");
    await userEvent.click(screen.getByRole("button", { name: "Tutup" }));
    expect(onOpenChange).toHaveBeenLastCalledWith(false);
    dialog.dispatchEvent(new Event("cancel", { cancelable: true }));
    expect(onOpenChange).toHaveBeenCalledTimes(2);
  });

  it("renders nothing inside while closed", () => {
    render(
      <Dialog open={false}>
        <DialogContent>
          <DialogTitle>Tersembunyi</DialogTitle>
        </DialogContent>
      </Dialog>,
    );
    expect(screen.queryByText("Tersembunyi")).not.toBeInTheDocument();
  });

  it("confirm dialog cannot be dismissed while processing", async () => {
    const onOpenChange = vi.fn();
    const onConfirm = vi.fn();
    const { rerender } = render(
      <LiteConfirmDialog
        open
        onOpenChange={onOpenChange}
        onConfirm={onConfirm}
        title="Kirim jawaban?"
        description="Semua soal sudah dijawab. Kirim sekarang?"
        confirmLabel="Kirim"
      />,
    );
    await userEvent.click(screen.getByRole("button", { name: "Kirim" }));
    expect(onConfirm).toHaveBeenCalledTimes(1);
    await userEvent.click(screen.getByRole("button", { name: "Batal" }));
    expect(onOpenChange).toHaveBeenCalledWith(false);

    onOpenChange.mockClear();
    rerender(
      <LiteConfirmDialog
        open
        processing
        onOpenChange={onOpenChange}
        onConfirm={onConfirm}
        title="Kirim jawaban?"
        confirmLabel="Kirim"
      />,
    );
    expect(screen.queryByRole("button", { name: "Tutup" })).not.toBeInTheDocument();
    screen.getByRole("dialog").dispatchEvent(new Event("cancel", { cancelable: true }));
    expect(onOpenChange).not.toHaveBeenCalled();
  });
});
