import { Loader2 } from "lucide-react";
import { useState, type FormEvent } from "react";

import { ApiError, errorMessage, type SetupRequest } from "@/api/client";
import { Button } from "@/components/ui/button";
import { PasswordField } from "@/components/ui/password-field";
import { TextField } from "@/components/ui/text-field";

export type SetupStep = 1 | 2 | 3 | "done";

export interface SetupWizardProps {
  /** Mengirim `POST /setup`; lempar `ApiError` bila ditolak server. */
  onSubmit: (body: SetupRequest) => Promise<unknown>;
  /** Dipanggil saat pengguna menekan tombol ke halaman login setelah selesai. */
  onFinished: () => void;
  /** Hanya untuk Storybook/tes: mulai di langkah tertentu. */
  initialStep?: SetupStep;
  /** Hanya untuk Storybook/tes: pesan error awal (mis. kode setup salah). */
  initialError?: string;
}

const STEP_TITLES: Record<Exclude<SetupStep, "done">, string> = {
  1: "Kode setup",
  2: "Nama sekolah",
  3: "Akun super admin",
};

type Values = SetupRequest;

const EMPTY: Values = {
  setup_token: "",
  school_name: "",
  admin_full_name: "",
  admin_username: "",
  admin_password: "",
};

const MIN_PASSWORD = 8;
const USERNAME_RE = /^[a-z0-9][a-z0-9._-]{2,31}$/;

/**
 * Wizard /setup tiga langkah (ADR-08, docs/TRD.md 17): kode setup → nama
 * sekolah (logo diunggah nanti) → akun super admin. Server memverifikasi
 * kode hanya saat submit; bila salah, wizard kembali ke langkah 1.
 */
export function SetupWizard({
  onSubmit,
  onFinished,
  initialStep = 1,
  initialError,
}: SetupWizardProps) {
  const [step, setStep] = useState<SetupStep>(initialStep);
  const [values, setValues] = useState<Values>(EMPTY);
  const [fieldErrors, setFieldErrors] = useState<Partial<Record<keyof Values, string>>>({});
  const [formError, setFormError] = useState<string | undefined>(initialError);
  const [pending, setPending] = useState(false);

  const set = (key: keyof Values) => (e: { target: { value: string } }) => {
    setValues((v) => ({ ...v, [key]: e.target.value }));
    setFieldErrors((f) => ({ ...f, [key]: undefined }));
  };

  const validateStep = (current: 1 | 2 | 3): boolean => {
    const errors: Partial<Record<keyof Values, string>> = {};
    if (current === 1 && values.setup_token.trim() === "") errors.setup_token = "Wajib diisi";
    if (current === 2 && values.school_name.trim() === "") errors.school_name = "Wajib diisi";
    if (current === 3) {
      if (values.admin_full_name.trim() === "") errors.admin_full_name = "Wajib diisi";
      if (!USERNAME_RE.test(values.admin_username)) {
        errors.admin_username =
          "Username 3–32 karakter: huruf kecil, angka, titik, garis bawah, atau strip";
      }
      if ([...values.admin_password].length < MIN_PASSWORD) {
        errors.admin_password = "Password minimal 8 karakter.";
      }
    }
    setFieldErrors(errors);
    return Object.keys(errors).length === 0;
  };

  const next = (e: FormEvent) => {
    e.preventDefault();
    if (step === "done") return;
    if (!validateStep(step)) return;
    setFormError(undefined);
    if (step === 1) setStep(2);
    else if (step === 2) setStep(3);
  };

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (!validateStep(3)) return;
    setPending(true);
    setFormError(undefined);
    try {
      await onSubmit({
        ...values,
        setup_token: values.setup_token.trim(),
        school_name: values.school_name.trim(),
        admin_full_name: values.admin_full_name.trim(),
        admin_username: values.admin_username.trim(),
      });
      setStep("done");
    } catch (error) {
      if (error instanceof ApiError) {
        if (error.code === "SETUP_TOKEN_INVALID") {
          setStep(1);
          setFormError(error.message);
        } else if (error.code === "SETUP_ALREADY_DONE") {
          setStep("done");
        } else if (error.code === "WEAK_PASSWORD") {
          setFieldErrors({ admin_password: error.message });
        } else if (error.code === "VALIDATION_ERROR" && error.fields?.length) {
          const next: Partial<Record<keyof Values, string>> = {};
          for (const f of error.fields) next[f.field as keyof Values] = f.message;
          setFieldErrors(next);
          setStep(next.school_name ? 2 : 3);
        } else {
          setFormError(error.message);
        }
      } else {
        setFormError(errorMessage(error));
      }
    } finally {
      setPending(false);
    }
  };

  if (step === "done") {
    return (
      <section aria-labelledby="setup-title" className="flex flex-col gap-4">
        <h1 id="setup-title" className="text-xl font-semibold text-text">
          Setup selesai
        </h1>
        <p className="text-base text-text-muted">
          Masuk dengan akun super admin yang baru dibuat. Logo dan warna sekolah bisa diatur nanti
          di Profil &amp; Tampilan Sekolah.
        </p>
        <Button type="button" onClick={onFinished} className="w-full">
          Ke halaman login
        </Button>
      </section>
    );
  }

  return (
    <form
      onSubmit={step === 3 ? submit : next}
      aria-label="Wizard setup awal"
      className="flex flex-col gap-4"
      noValidate
    >
      <header className="flex flex-col gap-1">
        <p className="text-sm text-text-muted">Langkah {step} dari 3</p>
        <h1 id="setup-title" className="text-xl font-semibold text-text">
          {STEP_TITLES[step]}
        </h1>
      </header>

      {formError ? (
        <p role="alert" className="rounded-md bg-danger-50 px-3 py-2 text-sm text-danger-600">
          {formError}
        </p>
      ) : null}

      {step === 1 ? (
        <TextField
          id="setup_token"
          label="Kode setup"
          value={values.setup_token}
          onChange={set("setup_token")}
          error={fieldErrors.setup_token}
          hint="Dicetak install.sh di terminal server saat instalasi."
          autoComplete="off"
          autoFocus
        />
      ) : null}

      {step === 2 ? (
        <TextField
          id="school_name"
          label="Nama sekolah"
          value={values.school_name}
          onChange={set("school_name")}
          error={fieldErrors.school_name}
          hint="Tampil di halaman login dan semua layar guru serta siswa. Logo opsional, bisa diunggah nanti."
          maxLength={200}
          autoFocus
        />
      ) : null}

      {step === 3 ? (
        <>
          <TextField
            id="admin_full_name"
            label="Nama lengkap"
            value={values.admin_full_name}
            onChange={set("admin_full_name")}
            error={fieldErrors.admin_full_name}
            maxLength={100}
            autoComplete="name"
            autoFocus
          />
          <TextField
            id="admin_username"
            label="Username"
            value={values.admin_username}
            onChange={set("admin_username")}
            error={fieldErrors.admin_username}
            hint="Huruf kecil, angka, titik, garis bawah, atau strip."
            autoComplete="username"
          />
          <PasswordField
            id="admin_password"
            label="Password"
            value={values.admin_password}
            onChange={set("admin_password")}
            error={fieldErrors.admin_password}
            hint="Minimal 8 karakter."
            autoComplete="new-password"
          />
        </>
      ) : null}

      <div className="mt-2 flex gap-3">
        {step > 1 ? (
          <Button
            type="button"
            variant="secondary"
            className="flex-1"
            disabled={pending}
            onClick={() => {
              setFormError(undefined);
              setStep(step === 3 ? 2 : 1);
            }}
          >
            Kembali
          </Button>
        ) : null}
        <Button type="submit" className="flex-1" disabled={pending}>
          {pending ? <Loader2 className="animate-spin" aria-hidden="true" /> : null}
          {step === 3 ? "Selesaikan setup" : "Lanjut"}
        </Button>
      </div>
    </form>
  );
}
