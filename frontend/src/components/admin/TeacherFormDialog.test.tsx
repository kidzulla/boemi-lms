import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { ApiError, type TeacherItem } from "@/api/client";
import { TeacherFormDialog } from "./TeacherFormDialog";

const teacher: TeacherItem = {
  id: "t1",
  full_name: "Budi Santoso",
  username: "budi.santoso",
  status: "active",
  active_rooms: 0,
  teaching: [],
  created_at: "2026-01-01T00:00:00Z",
};

async function fillForm(user: ReturnType<typeof userEvent.setup>) {
  await user.type(screen.getByLabelText("Nama lengkap"), "Budi Santoso, S.Pd.");
  await user.type(screen.getByLabelText("Password"), "guru-7a-2026");
}

describe("TeacherFormDialog", () => {
  it("suggests a username from the name and submits the trimmed values", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn().mockResolvedValue(teacher);
    const onSuccess = vi.fn();
    render(
      <TeacherFormDialog
        open
        onOpenChange={() => undefined}
        onSubmit={onSubmit}
        onSuccess={onSuccess}
      />,
    );
    await fillForm(user);
    expect(screen.getByLabelText("Username")).toHaveValue("budi.santoso");
    await user.click(screen.getByRole("button", { name: "Simpan guru" }));
    await waitFor(() =>
      expect(onSubmit).toHaveBeenCalledWith({
        full_name: "Budi Santoso, S.Pd.",
        username: "budi.santoso",
        password: "guru-7a-2026",
      }),
    );
    expect(onSuccess).toHaveBeenCalledWith(
      teacher,
      expect.objectContaining({ password: "guru-7a-2026" }),
    );
  });

  it("maps server field errors, focuses the first invalid field and keeps other values", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn().mockRejectedValue(
      new ApiError(422, {
        code: "VALIDATION_ERROR",
        message: "Periksa isian.",
        fields: [{ field: "username", message: "Username sudah dipakai. Pilih username lain." }],
      }),
    );
    render(
      <TeacherFormDialog
        open
        onOpenChange={() => undefined}
        onSubmit={onSubmit}
        onSuccess={() => undefined}
      />,
    );
    await fillForm(user);
    await user.click(screen.getByRole("button", { name: "Simpan guru" }));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Username sudah dipakai. Pilih username lain.");
    expect(screen.getByLabelText("Username")).toHaveFocus();
    expect(screen.getByLabelText("Nama lengkap")).toHaveValue("Budi Santoso, S.Pd.");
    expect(screen.getByLabelText("Password")).toHaveValue("guru-7a-2026");
  });

  it("shows the password message on WEAK_PASSWORD", async () => {
    const user = userEvent.setup();
    const onSubmit = vi
      .fn()
      .mockRejectedValue(
        new ApiError(422, { code: "WEAK_PASSWORD", message: "Password terlalu lemah" }),
      );
    render(
      <TeacherFormDialog
        open
        onOpenChange={() => undefined}
        onSubmit={onSubmit}
        onSuccess={() => undefined}
      />,
    );
    await fillForm(user);
    await user.click(screen.getByRole("button", { name: "Simpan guru" }));
    expect(await screen.findByText("Password minimal 8 karakter.")).toBeInTheDocument();
    expect(screen.getByLabelText("Password")).toHaveFocus();
  });

  it("shows the password from the start in the create form", () => {
    render(
      <TeacherFormDialog
        open
        onOpenChange={() => undefined}
        onSubmit={vi.fn()}
        onSuccess={() => undefined}
      />,
    );
    expect(screen.getByLabelText("Password")).toHaveAttribute("type", "text");
    expect(screen.getByRole("button", { name: "Sembunyikan password" })).toBeInTheDocument();
  });
});
