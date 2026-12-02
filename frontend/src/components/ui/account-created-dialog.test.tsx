import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { AccountCreatedDialog } from "./account-created-dialog";

describe("AccountCreatedDialog", () => {
  it("shows the password, copies login data and offers two next actions", async () => {
    const user = userEvent.setup();
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    const onPrimary = vi.fn();
    const onSecondary = vi.fn();

    render(
      <AccountCreatedDialog
        open
        onOpenChange={() => undefined}
        kind="teacher"
        account={{ full_name: "Budi Santoso", username: "budi.santoso", password: "guru-7a-2026" }}
        onPrimary={onPrimary}
        onSecondary={onSecondary}
      />,
    );

    expect(screen.getByRole("heading", { name: "Akun guru dibuat" })).toBeInTheDocument();
    expect(
      screen.getByText("Sampaikan data login ini langsung ke Budi Santoso."),
    ).toBeInTheDocument();
    expect(screen.getByText("guru-7a-2026")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Salin data login" }));
    expect(writeText).toHaveBeenCalledWith(
      "Nama: Budi Santoso\nUsername: budi.santoso\nPassword: guru-7a-2026",
    );
    expect(await screen.findByRole("button", { name: "Tersalin" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Tambah guru lain" }));
    expect(onSecondary).toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Atur pengampu" }));
    expect(onPrimary).toHaveBeenCalled();
  });

  it("renders student variant with class and NISN", () => {
    render(
      <AccountCreatedDialog
        open
        onOpenChange={() => undefined}
        kind="student"
        account={{
          full_name: "Adinda Putri",
          username: "adinda.putri",
          password: "siswa7a2026",
          class_name: "7A",
          nisn: "0051234567",
        }}
        onPrimary={() => undefined}
        onSecondary={() => undefined}
      />,
    );
    expect(screen.getByRole("heading", { name: "Akun siswa dibuat" })).toBeInTheDocument();
    expect(
      screen.getByText("Sampaikan data login ini ke Adinda Putri atau wali kelas 7A."),
    ).toBeInTheDocument();
    expect(screen.getByText("0051234567")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Selesai" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Tambah siswa lain di 7A" })).toBeInTheDocument();
  });

  it("renders proctor variant with role row and Selesai as primary", async () => {
    const user = userEvent.setup();
    const onPrimary = vi.fn();
    const onSecondary = vi.fn();
    render(
      <AccountCreatedDialog
        open
        onOpenChange={() => undefined}
        kind="proctor"
        account={{ full_name: "Agus Wibowo", username: "agus.wibowo", password: "awas-ujian-27" }}
        onPrimary={onPrimary}
        onSecondary={onSecondary}
      />,
    );
    expect(screen.getByRole("heading", { name: "Akun pengawas dibuat" })).toBeInTheDocument();
    expect(
      screen.getByText("Sampaikan data login ini langsung ke Agus Wibowo."),
    ).toBeInTheDocument();
    expect(screen.getByText("Peran")).toBeInTheDocument();
    expect(screen.getByText("Pengawas")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Tambah pengawas lain" }));
    expect(onSecondary).toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Selesai" }));
    expect(onPrimary).toHaveBeenCalled();
  });
});
