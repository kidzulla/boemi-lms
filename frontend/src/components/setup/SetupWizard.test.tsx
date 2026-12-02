import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { ApiError } from "@/api/client";
import { SetupWizard } from "./SetupWizard";

async function fillToStep3(user: ReturnType<typeof userEvent.setup>) {
  await user.type(screen.getByLabelText("Kode setup"), "token-rahasia");
  await user.click(screen.getByRole("button", { name: "Lanjut" }));
  await user.type(screen.getByLabelText("Nama sekolah"), "SMP Nusantara 1");
  await user.click(screen.getByRole("button", { name: "Lanjut" }));
  await user.type(screen.getByLabelText("Nama lengkap"), "Operator");
  await user.type(screen.getByLabelText("Username"), "admin");
  await user.type(screen.getByLabelText("Password"), "rahasia-kuat");
}

describe("SetupWizard", () => {
  it("walks through three steps and submits the trimmed payload", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn().mockResolvedValue(undefined);
    const onFinished = vi.fn();
    render(<SetupWizard onSubmit={onSubmit} onFinished={onFinished} />);

    expect(screen.getByRole("heading", { name: "Kode setup" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Lanjut" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Wajib diisi");

    await fillToStep3(user);
    await user.click(screen.getByRole("button", { name: "Selesaikan setup" }));

    await waitFor(() => expect(onSubmit).toHaveBeenCalledTimes(1));
    expect(onSubmit).toHaveBeenCalledWith({
      setup_token: "token-rahasia",
      school_name: "SMP Nusantara 1",
      admin_full_name: "Operator",
      admin_username: "admin",
      admin_password: "rahasia-kuat",
    });
    expect(await screen.findByRole("heading", { name: "Setup selesai" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Ke halaman login" }));
    expect(onFinished).toHaveBeenCalled();
  });

  it("rejects a short password before calling the server", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn();
    render(<SetupWizard onSubmit={onSubmit} onFinished={() => undefined} initialStep={3} />);
    await user.type(screen.getByLabelText("Nama lengkap"), "Operator");
    await user.type(screen.getByLabelText("Username"), "admin");
    await user.type(screen.getByLabelText("Password"), "pendek7");
    await user.click(screen.getByRole("button", { name: "Selesaikan setup" }));
    expect(screen.getByText("Password minimal 8 karakter.")).toBeInTheDocument();
    expect(onSubmit).not.toHaveBeenCalled();
  });

  it("returns to step 1 with the standard message when the token is wrong", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn().mockRejectedValue(
      new ApiError(403, {
        code: "SETUP_TOKEN_INVALID",
        message: "Kode setup tidak cocok. Lihat output install.sh di server.",
      }),
    );
    render(<SetupWizard onSubmit={onSubmit} onFinished={() => undefined} />);
    await fillToStep3(user);
    await user.click(screen.getByRole("button", { name: "Selesaikan setup" }));

    expect(await screen.findByRole("heading", { name: "Kode setup" })).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Kode setup tidak cocok. Lihat output install.sh di server.",
    );
    // Nilai yang sudah diisi tidak hilang.
    expect(screen.getByLabelText("Kode setup")).toHaveValue("token-rahasia");
  });

  it("shows server field errors on the matching step", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn().mockRejectedValue(
      new ApiError(422, {
        code: "VALIDATION_ERROR",
        message: "Maksimal 200 karakter",
        fields: [{ field: "school_name", message: "Maksimal 200 karakter" }],
      }),
    );
    render(<SetupWizard onSubmit={onSubmit} onFinished={() => undefined} />);
    await fillToStep3(user);
    await user.click(screen.getByRole("button", { name: "Selesaikan setup" }));
    expect(await screen.findByRole("heading", { name: "Nama sekolah" })).toBeInTheDocument();
    expect(screen.getByText("Maksimal 200 karakter")).toBeInTheDocument();
  });
});
