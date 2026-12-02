import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import type { ProctorItem } from "@/api/client";
import { ProctorFormDialog } from "./ProctorFormDialog";

const proctor: ProctorItem = {
  id: "p1",
  full_name: "Agus Wibowo",
  username: "agus.wibowo",
  status: "active",
  created_at: "2026-11-01T00:00:00Z",
};

describe("ProctorFormDialog", () => {
  it("uses proctor copy and submits name, suggested username and password", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn().mockResolvedValue(proctor);
    const onSuccess = vi.fn();
    render(
      <ProctorFormDialog
        open
        onOpenChange={() => undefined}
        onSubmit={onSubmit}
        onSuccess={onSuccess}
      />,
    );
    expect(screen.getByRole("heading", { name: "Tambah pengawas" })).toBeInTheDocument();
    expect(
      screen.getByText(
        "Pengawas login dengan username dan password ini, lalu memantau ujian lewat Room ID.",
      ),
    ).toBeInTheDocument();

    await user.type(screen.getByLabelText("Nama lengkap"), "Agus Wibowo");
    await user.type(screen.getByLabelText("Password"), "awas-ujian-27");
    await user.click(screen.getByRole("button", { name: "Simpan pengawas" }));

    const values = { full_name: "Agus Wibowo", username: "agus.wibowo", password: "awas-ujian-27" };
    expect(onSubmit).toHaveBeenCalledWith(values);
    expect(onSuccess).toHaveBeenCalledWith(proctor, values);
  });

  it("rejects a password shorter than 8 characters before calling the server", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn();
    render(
      <ProctorFormDialog
        open
        onOpenChange={() => undefined}
        onSubmit={onSubmit}
        onSuccess={() => undefined}
      />,
    );
    await user.type(screen.getByLabelText("Nama lengkap"), "Agus Wibowo");
    await user.type(screen.getByLabelText("Password"), "1234567");
    await user.click(screen.getByRole("button", { name: "Simpan pengawas" }));
    expect(screen.getByText("Password minimal 8 karakter.")).toBeInTheDocument();
    expect(onSubmit).not.toHaveBeenCalled();
  });

  it("edits without a password field", () => {
    render(
      <ProctorFormDialog
        open
        onOpenChange={() => undefined}
        editing={proctor}
        onSubmit={vi.fn()}
        onSuccess={() => undefined}
      />,
    );
    expect(screen.getByRole("heading", { name: "Ubah pengawas" })).toBeInTheDocument();
    expect(screen.queryByLabelText("Password")).not.toBeInTheDocument();
    expect(screen.getByLabelText("Username")).toHaveValue("agus.wibowo");
  });
});
