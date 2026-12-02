import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { ApiError } from "@/api/client";
import { StudentFormDialog } from "./StudentFormDialog";

const classes = [
  { value: "c7a", label: "7A · 2026/2027" },
  { value: "c7b", label: "7B · 2026/2027" },
];

describe("StudentFormDialog", () => {
  it("asks to create a class first when there is no active class", async () => {
    const user = userEvent.setup();
    const onCreateClass = vi.fn();
    render(
      <StudentFormDialog
        open
        onOpenChange={() => undefined}
        classes={[]}
        onSubmit={vi.fn()}
        onSuccess={() => undefined}
        onCreateClass={onCreateClass}
      />,
    );
    expect(screen.getByRole("heading", { name: "Buat kelas dulu" })).toBeInTheDocument();
    expect(
      screen.getByText(
        "Setiap siswa harus masuk satu kelas. Belum ada kelas aktif di sekolah ini.",
      ),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Nanti" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Buat kelas" }));
    expect(onCreateClass).toHaveBeenCalled();
  });

  it("renders the form with the default class and validates NISN locally", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn();
    render(
      <StudentFormDialog
        open
        onOpenChange={() => undefined}
        classes={classes}
        defaultClassId="c7b"
        onSubmit={onSubmit}
        onSuccess={() => undefined}
        onCreateClass={() => undefined}
      />,
    );
    expect(screen.getByRole("heading", { name: "Tambah siswa" })).toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "Kelas" })).toHaveTextContent("7B · 2026/2027");
    await user.type(screen.getByLabelText("Nama lengkap"), "Adinda Putri");
    expect(screen.getByLabelText("Username")).toHaveValue("adinda.putri");
    await user.type(screen.getByLabelText("NISN (opsional)"), "123");
    await user.type(screen.getByLabelText("Password"), "siswa7a2026");
    await user.click(screen.getByRole("button", { name: "Simpan siswa" }));
    expect(await screen.findByText("NISN harus 10 angka.")).toBeInTheDocument();
    expect(screen.getByLabelText("NISN (opsional)")).toHaveFocus();
    expect(onSubmit).not.toHaveBeenCalled();
  });

  it("shows server field errors such as a duplicate NISN", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn().mockRejectedValue(
      new ApiError(422, {
        code: "VALIDATION_ERROR",
        message: "Periksa isian.",
        fields: [{ field: "nisn", message: "NISN sudah terdaftar." }],
      }),
    );
    render(
      <StudentFormDialog
        open
        onOpenChange={() => undefined}
        classes={classes}
        onSubmit={onSubmit}
        onSuccess={() => undefined}
        onCreateClass={() => undefined}
      />,
    );
    await user.type(screen.getByLabelText("Nama lengkap"), "Adinda Putri");
    await user.type(screen.getByLabelText("NISN (opsional)"), "0051234567");
    await user.type(screen.getByLabelText("Password"), "siswa7a2026");
    await user.click(screen.getByRole("button", { name: "Simpan siswa" }));
    expect(await screen.findByText("NISN sudah terdaftar.")).toBeInTheDocument();
    expect(screen.getByLabelText("Nama lengkap")).toHaveValue("Adinda Putri");
  });

  it("allows an empty NISN so it can be filled in later", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn().mockResolvedValue({ id: "s1" });
    render(
      <StudentFormDialog
        open
        onOpenChange={() => undefined}
        classes={classes}
        onSubmit={onSubmit}
        onSuccess={() => undefined}
        onCreateClass={() => undefined}
      />,
    );
    expect(screen.getByText("10 angka. Boleh dikosongkan dan diisi nanti.")).toBeInTheDocument();
    await user.type(screen.getByLabelText("Nama lengkap"), "Adinda Putri");
    await user.type(screen.getByLabelText("Password"), "siswa7a2026");
    await user.click(screen.getByRole("button", { name: "Simpan siswa" }));
    expect(onSubmit).toHaveBeenCalledWith(expect.objectContaining({ nisn: "" }));
  });
});
