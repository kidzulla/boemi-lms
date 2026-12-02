import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { LoginForm } from "./LoginForm";
import { BrandingProvider } from "@/lib/branding/BrandingProvider";
import { neutralBranding } from "@/lib/branding/branding";

describe("LoginForm", () => {
  it("renders username, password and submit button with neutral branding", () => {
    render(
      <BrandingProvider value={neutralBranding}>
        <LoginForm onSubmit={() => undefined} />
      </BrandingProvider>,
    );
    expect(screen.getByRole("heading", { name: "Masuk" })).toBeInTheDocument();
    expect(screen.getByLabelText("Username")).toBeInTheDocument();
    expect(screen.getByLabelText("Password")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Masuk" })).toBeInTheDocument();
  });

  it("shows the school name and welcome text from branding", () => {
    render(
      <BrandingProvider
        value={{
          ...neutralBranding,
          name: "SMP Nusantara 1",
          login_welcome_text: "Selamat datang",
          app_version: "0.1.0",
        }}
      >
        <LoginForm onSubmit={() => undefined} />
      </BrandingProvider>,
    );
    expect(screen.getByRole("heading", { name: "SMP Nusantara 1" })).toBeInTheDocument();
    expect(screen.getByText("Selamat datang")).toBeInTheDocument();
    expect(screen.getByText("Didukung Boemi LMS v0.1.0")).toBeInTheDocument();
  });

  it("submits trimmed username and shows server errors", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn();
    const { rerender } = render(
      <BrandingProvider value={neutralBranding}>
        <LoginForm onSubmit={onSubmit} />
      </BrandingProvider>,
    );
    await user.click(screen.getByRole("button", { name: "Masuk" }));
    expect(onSubmit).not.toHaveBeenCalled();
    expect(screen.getAllByRole("alert")).toHaveLength(2);

    await user.type(screen.getByLabelText("Username"), "  admin ");
    await user.type(screen.getByLabelText("Password"), "rahasia-kuat");
    await user.click(screen.getByRole("button", { name: "Masuk" }));
    expect(onSubmit).toHaveBeenCalledWith({ username: "admin", password: "rahasia-kuat" });

    rerender(
      <BrandingProvider value={neutralBranding}>
        <LoginForm onSubmit={onSubmit} error="Username atau password salah" />
      </BrandingProvider>,
    );
    expect(screen.getByRole("alert")).toHaveTextContent("Username atau password salah");
  });

  it("toggles password visibility with the eye icon", async () => {
    const user = userEvent.setup();
    render(
      <BrandingProvider value={neutralBranding}>
        <LoginForm onSubmit={() => undefined} />
      </BrandingProvider>,
    );
    const field = screen.getByLabelText("Password");
    expect(field).toHaveAttribute("type", "password");
    await user.click(screen.getByRole("button", { name: "Tampilkan password" }));
    expect(field).toHaveAttribute("type", "text");
    expect(screen.getByRole("button", { name: "Sembunyikan password" })).toBeInTheDocument();
  });
});
