import { useState, type FormEvent } from "react";

import { Button } from "@/components/ui/button";
import { PasswordField } from "@/components/ui/password-field";
import { SchoolLogo } from "@/components/ui/school-logo";
import { TextField } from "@/components/ui/text-field";
import { useBranding, usePageTitle } from "@/lib/branding/BrandingProvider";
import { cn } from "@/lib/utils";

export interface LoginFormProps {
  onSubmit: (values: { username: string; password: string }) => void;
  pending?: boolean;
  /** Pesan dari server (401/403/429) atau jaringan. */
  error?: string;
}

/**
 * Halaman login berbranding (docs/DESIGN_SYSTEM.md 3): logo/inisial, nama
 * sekolah, teks sambutan, form username + password. Bila ada `login_bg_url`,
 * gambar memenuhi panel kiri di desktop dan menjadi latar redup di HP.
 * Tanpa router: dipasang oleh `LoginPage`.
 */
export function LoginForm({ onSubmit, pending = false, error }: LoginFormProps) {
  const branding = useBranding();
  usePageTitle("Masuk");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [fieldErrors, setFieldErrors] = useState<{ username?: string; password?: string }>({});
  const hasBackground = Boolean(branding.login_bg_url);

  const submit = (e: FormEvent) => {
    e.preventDefault();
    const errors: typeof fieldErrors = {};
    if (username.trim() === "") errors.username = "Wajib diisi";
    if (password === "") errors.password = "Wajib diisi";
    setFieldErrors(errors);
    if (Object.keys(errors).length > 0) return;
    onSubmit({ username: username.trim(), password });
  };

  return (
    <main className="relative flex min-h-dvh bg-surface-muted">
      {hasBackground ? (
        <>
          {/* HP: latar redup di belakang isi */}
          <div
            aria-hidden="true"
            className="absolute inset-0 bg-cover bg-center opacity-30 lg:hidden"
            style={{ backgroundImage: `url("${branding.login_bg_url}")` }}
          />
          {/* Desktop: panel kiri */}
          <div
            aria-hidden="true"
            className="hidden flex-1 border-r border-border bg-primary-600 bg-cover bg-center lg:block"
            style={{ backgroundImage: `url("${branding.login_bg_url}")` }}
          />
        </>
      ) : null}
      <section
        aria-labelledby="login-title"
        className={cn(
          "relative mx-auto flex w-full max-w-md flex-col gap-6 px-4 pb-6 pt-12 lg:justify-center lg:px-8",
          hasBackground && "lg:mx-0 lg:max-w-lg",
        )}
      >
        <header className="flex flex-col items-center gap-3 text-center lg:mt-auto">
          <SchoolLogo
            name={branding.name}
            logoUrl={branding.logo_url}
            size="lg"
            className="rounded-full"
          />
          <h1
            id="login-title"
            className="max-w-full truncate text-2xl font-bold text-text"
            title={branding.name || undefined}
          >
            {branding.name || "Masuk"}
          </h1>
          {branding.login_welcome_text ? (
            <p className="text-text-muted">{branding.login_welcome_text}</p>
          ) : null}
        </header>

        <form
          className="flex flex-col gap-4 rounded-lg border border-border bg-surface p-4"
          onSubmit={submit}
          noValidate
        >
          {error ? (
            <p role="alert" className="rounded-md bg-danger-50 px-3 py-2 text-sm text-danger-600">
              {error}
            </p>
          ) : null}
          <TextField
            id="username"
            label="Username"
            name="username"
            autoComplete="username"
            autoCapitalize="none"
            value={username}
            onChange={(e) => {
              setUsername(e.target.value);
              setFieldErrors((f) => ({ ...f, username: undefined }));
            }}
            error={fieldErrors.username}
            disabled={pending}
          />
          <PasswordField
            id="password"
            label="Password"
            name="password"
            autoComplete="current-password"
            value={password}
            onChange={(e) => {
              setPassword(e.target.value);
              setFieldErrors((f) => ({ ...f, password: undefined }));
            }}
            error={fieldErrors.password}
            disabled={pending}
          />
          <Button type="submit" size="lg" className="w-full" loading={pending}>
            Masuk
          </Button>
        </form>

        <p className="text-center text-sm text-text-muted">
          Lupa password? Hubungi admin sekolah untuk mengaturnya ulang.
        </p>
        <footer className="mt-auto text-center text-xs text-text-muted">
          Didukung Boemi LMS{branding.app_version ? ` v${branding.app_version}` : ""}
        </footer>
      </section>
    </main>
  );
}
