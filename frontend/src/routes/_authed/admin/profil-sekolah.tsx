import { useQuery } from "@tanstack/react-query";
import { createFileRoute } from "@tanstack/react-router";
import { useEffect, useMemo, useState, type CSSProperties, type FormEvent } from "react";

import {
  ApiError,
  errorMessage,
  type SchoolProfileResponse,
  type UpdateSchoolProfileRequest,
} from "@/api/client";
import { PageHeader } from "@/components/admin/PageHeader";
import { BrandColorField } from "@/components/ui/brand-color-field";
import { Button } from "@/components/ui/button";
import { ImageUploader } from "@/components/ui/image-uploader";
import { SchoolLogo } from "@/components/ui/school-logo";
import { StatusBadge } from "@/components/ui/status-badge";
import { TextField } from "@/components/ui/text-field";
import { TextareaField } from "@/components/ui/textarea";
import { useToast } from "@/components/ui/toast";
import { fieldErrors } from "@/lib/admin/errors";
import {
  useDeleteLoginBackground,
  useDeleteLogo,
  useUpdateSchoolProfile,
  useUploadLoginBackground,
  useUploadLogo,
} from "@/lib/admin/hooks";
import { schoolProfileQueryOptions } from "@/lib/admin/queries";
import { usePageTitle } from "@/lib/branding/BrandingProvider";
import {
  DEFAULT_PRIMARY_HEX,
  buildPalette,
  cssVarsFor,
  normalizeHex,
} from "@/lib/branding/palette";

export const Route = createFileRoute("/_authed/admin/profil-sekolah")({
  component: SchoolProfilePage,
});

interface FormValues {
  name: string;
  npsn: string;
  headmaster_name: string;
  address: string;
  phone: string;
  email: string;
  primary_color: string;
  login_welcome_text: string;
}

type FieldKey = keyof FormValues;
const WELCOME_MAX = 280;

function fromProfile(p: SchoolProfileResponse): FormValues {
  return {
    name: p.name,
    npsn: p.npsn ?? "",
    headmaster_name: p.headmaster_name ?? "",
    address: p.address ?? "",
    phone: p.phone ?? "",
    email: p.email ?? "",
    primary_color: normalizeHex(p.primary_color) ?? DEFAULT_PRIMARY_HEX,
    login_welcome_text: p.login_welcome_text ?? "",
  };
}

const EMPTY: FormValues = {
  name: "",
  npsn: "",
  headmaster_name: "",
  address: "",
  phone: "",
  email: "",
  primary_color: DEFAULT_PRIMARY_HEX,
  login_welcome_text: "",
};

function toRequest(v: FormValues): UpdateSchoolProfileRequest {
  const opt = (s: string) => (s.trim() === "" ? null : s.trim());
  return {
    name: v.name.trim(),
    npsn: opt(v.npsn),
    headmaster_name: opt(v.headmaster_name),
    address: opt(v.address),
    phone: opt(v.phone),
    email: opt(v.email),
    primary_color: v.primary_color,
    login_welcome_text: opt(v.login_welcome_text),
  };
}

function isEqual(a: FormValues, b: FormValues): boolean {
  return (Object.keys(a) as FieldKey[]).every((k) => a[k] === b[k]);
}

function SchoolProfilePage() {
  usePageTitle("Profil sekolah");
  const { toast } = useToast();
  const profile = useQuery(schoolProfileQueryOptions);
  const saved = useMemo(() => (profile.data ? fromProfile(profile.data) : EMPTY), [profile.data]);

  const [values, setValues] = useState<FormValues>(EMPTY);
  const [errors, setErrors] = useState<Partial<Record<FieldKey, string>>>({});
  const [formError, setFormError] = useState<string | undefined>();
  useEffect(() => setValues(saved), [saved]);

  const update = useUpdateSchoolProfile();
  const uploadLogo = useUploadLogo();
  const deleteLogo = useDeleteLogo();
  const uploadBg = useUploadLoginBackground();
  const deleteBg = useDeleteLoginBackground();

  const dirty = !isEqual(values, saved);
  const set = (key: FieldKey, value: string) => {
    setValues((v) => ({ ...v, [key]: value }));
    setErrors((e) => ({ ...e, [key]: undefined }));
  };

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (values.name.trim() === "") {
      setErrors({ name: "Wajib diisi" });
      return;
    }
    setFormError(undefined);
    update.mutate(toRequest(values), {
      onSuccess: () => toast({ title: "Profil sekolah disimpan", variant: "success" }),
      onError: (err) => {
        if (err instanceof ApiError && err.code === "COLOR_CONTRAST_TOO_LOW") {
          setErrors({ primary_color: err.message });
        } else if (err instanceof ApiError && err.code === "VALIDATION_ERROR") {
          const fe = fieldErrors(err) as Partial<Record<FieldKey, string>>;
          setErrors(fe);
          if (Object.keys(fe).length === 0) setFormError(err.message);
        } else {
          setFormError(errorMessage(err));
        }
      },
    });
  };

  const imageError = (err: unknown) => fieldErrors(err).file ?? errorMessage(err);
  const logoUrl = profile.data?.logo_url ?? null;
  const bgUrl = profile.data?.login_bg_url ?? null;
  const previewVars = cssVarsFor(buildPalette(values.primary_color)) as CSSProperties;
  const previewName = values.name.trim() || "Nama sekolah";

  return (
    <form onSubmit={submit} noValidate className="flex flex-col gap-6">
      <PageHeader
        title="Profil sekolah"
        description="Identitas ini tampil di halaman login, header semua halaman, dan judul tab browser. Guru dan siswa tidak bisa mengubahnya."
        actions={
          <>
            <Button
              type="button"
              variant="secondary"
              disabled={!dirty || update.isPending}
              onClick={() => {
                setValues(saved);
                setErrors({});
                setFormError(undefined);
              }}
            >
              Batal
            </Button>
            <Button type="submit" disabled={!dirty || profile.isPending} loading={update.isPending}>
              Simpan perubahan
            </Button>
          </>
        }
      />

      {formError ? (
        <p role="alert" className="rounded-md bg-danger-50 px-3 py-2 text-sm text-danger-600">
          {formError}
        </p>
      ) : null}

      <div className="grid gap-6 lg:grid-cols-[2fr_1fr]">
        <div className="flex flex-col gap-6">
          <section
            aria-labelledby="profile-title"
            className="flex flex-col gap-4 rounded-lg bg-surface p-4 shadow-card sm:p-6"
          >
            <h2 id="profile-title" className="text-lg font-semibold text-text">
              Profil
            </h2>
            <TextField
              id="school-name"
              label="Nama sekolah"
              value={values.name}
              onChange={(e) => set("name", e.target.value)}
              error={errors.name}
              required
              maxLength={200}
              disabled={profile.isPending}
            />
            <div className="grid gap-4 sm:grid-cols-2">
              <TextField
                id="school-npsn"
                label="NPSN"
                value={values.npsn}
                onChange={(e) => set("npsn", e.target.value)}
                error={errors.npsn}
                hint="8 angka"
                inputMode="numeric"
                maxLength={8}
                className="font-mono"
                disabled={profile.isPending}
              />
              <TextField
                id="school-headmaster"
                label="Nama kepala sekolah"
                value={values.headmaster_name}
                onChange={(e) => set("headmaster_name", e.target.value)}
                error={errors.headmaster_name}
                maxLength={100}
                disabled={profile.isPending}
              />
            </div>
            <TextareaField
              id="school-address"
              label="Alamat"
              value={values.address}
              onChange={(e) => set("address", e.target.value)}
              error={errors.address}
              rows={3}
              disabled={profile.isPending}
            />
            <div className="grid gap-4 sm:grid-cols-2">
              <TextField
                id="school-phone"
                label="Telepon"
                type="tel"
                value={values.phone}
                onChange={(e) => set("phone", e.target.value)}
                error={errors.phone}
                disabled={profile.isPending}
              />
              <TextField
                id="school-email"
                label="Email"
                type="email"
                value={values.email}
                onChange={(e) => set("email", e.target.value)}
                error={errors.email}
                disabled={profile.isPending}
              />
            </div>
          </section>

          <section
            aria-labelledby="appearance-title"
            className="flex flex-col gap-6 rounded-lg bg-surface p-4 shadow-card sm:p-6"
          >
            <h2 id="appearance-title" className="text-lg font-semibold text-text">
              Tampilan
            </h2>
            <ImageUploader
              label="Logo (opsional)"
              kind="logo"
              emptyText="Belum ada logo"
              hint="Tanpa logo, inisial sekolah yang tampil. Favicon dibuat otomatis dari logo."
              value={
                logoUrl ? { url: logoUrl, name: "Logo sekolah", sizeLabel: "WebP 512 px" } : null
              }
              uploading={uploadLogo.isPending || deleteLogo.isPending}
              error={uploadLogo.isError ? imageError(uploadLogo.error) : undefined}
              onUpload={(file) =>
                uploadLogo.mutateAsync(file).then(
                  () => toast({ title: "Logo diperbarui", variant: "success" }),
                  () => undefined,
                )
              }
              onRemove={() =>
                deleteLogo.mutate(undefined, {
                  onSuccess: () => toast({ title: "Logo dihapus", variant: "success" }),
                  onError: (err) => toast({ title: errorMessage(err), variant: "error" }),
                })
              }
            />
            <BrandColorField
              value={values.primary_color}
              onChange={(hex) => set("primary_color", hex)}
              error={errors.primary_color}
            />
            <ImageUploader
              label="Gambar latar halaman login (opsional)"
              kind="background"
              emptyText="Belum ada gambar latar"
              hint="Tampil di panel kiri halaman login desktop dan sebagai latar redup di HP. Maks 1920 px."
              value={
                bgUrl
                  ? { url: bgUrl, name: "Latar halaman login", sizeLabel: "WebP maks 1920 px" }
                  : null
              }
              uploading={uploadBg.isPending || deleteBg.isPending}
              error={uploadBg.isError ? imageError(uploadBg.error) : undefined}
              onUpload={(file) =>
                uploadBg.mutateAsync(file).then(
                  () => toast({ title: "Gambar latar diperbarui", variant: "success" }),
                  () => undefined,
                )
              }
              onRemove={() =>
                deleteBg.mutate(undefined, {
                  onSuccess: () => toast({ title: "Gambar latar dihapus", variant: "success" }),
                  onError: (err) => toast({ title: errorMessage(err), variant: "error" }),
                })
              }
            />
            <TextareaField
              id="school-welcome"
              label="Teks sambutan halaman login"
              value={values.login_welcome_text}
              onChange={(e) => set("login_welcome_text", e.target.value.slice(0, WELCOME_MAX))}
              error={errors.login_welcome_text}
              maxLength={WELCOME_MAX}
              rows={3}
              counter={`${[...values.login_welcome_text].length} / ${WELCOME_MAX}`}
              placeholder="Contoh: Selamat datang di ujian daring sekolah kita."
              disabled={profile.isPending}
            />
          </section>
        </div>

        <aside className="lg:sticky lg:top-8 lg:self-start">
          <section
            aria-labelledby="preview-title"
            className="flex flex-col gap-4 rounded-lg bg-surface p-4 shadow-card"
          >
            <div className="flex items-center justify-between gap-2">
              <h2 id="preview-title" className="text-lg font-semibold text-text">
                Pratinjau
              </h2>
              <span className="rounded-sm bg-surface-muted px-2 py-0.5 text-xs font-medium text-text-muted">
                Langsung berubah
              </span>
            </div>

            {/* Palet pratinjau dari nilai form, bukan yang tersimpan */}
            <div style={previewVars} className="flex flex-col gap-4">
              <div className="flex flex-col gap-2">
                <p className="text-xs font-semibold uppercase tracking-wide text-text-muted">
                  Header dan tombol
                </p>
                <div className="flex flex-col gap-3 rounded-md border border-border p-3">
                  <div className="flex items-center gap-2">
                    <SchoolLogo name={previewName} logoUrl={logoUrl} size="sm" />
                    <span className="truncate text-sm font-semibold text-text" title={previewName}>
                      {previewName}
                    </span>
                  </div>
                  <div className="flex flex-wrap items-center gap-2">
                    <Button type="button" size="sm" tabIndex={-1} aria-hidden="true">
                      Buat room
                    </Button>
                    <StatusBadge kind="active" />
                    <span className="rounded-md bg-primary-50 px-2 py-1 text-xs font-medium text-primary-700">
                      Menu aktif
                    </span>
                  </div>
                </div>
              </div>

              <div className="flex flex-col gap-2">
                <p className="text-xs font-semibold uppercase tracking-wide text-text-muted">
                  Halaman login (desktop)
                </p>
                <div className="grid grid-cols-[2fr_3fr] overflow-hidden rounded-md border border-border">
                  <div
                    aria-hidden="true"
                    className="min-h-32 bg-primary-600 bg-cover bg-center"
                    style={bgUrl ? { backgroundImage: `url("${bgUrl}")` } : undefined}
                  />
                  <div className="flex flex-col items-center gap-2 bg-surface-muted p-3 text-center">
                    <SchoolLogo name={previewName} logoUrl={logoUrl} size="md" />
                    <p className="w-full truncate text-sm font-semibold text-text">{previewName}</p>
                    {values.login_welcome_text.trim() ? (
                      <p className="line-clamp-3 text-xs text-text-muted">
                        {values.login_welcome_text}
                      </p>
                    ) : null}
                    <div className="mt-1 flex w-full flex-col gap-1">
                      <div
                        aria-hidden="true"
                        className="h-5 rounded-sm border border-border bg-surface"
                      />
                      <div
                        aria-hidden="true"
                        className="h-5 rounded-sm border border-border bg-surface"
                      />
                      <div aria-hidden="true" className="h-6 rounded-sm bg-primary-600" />
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </section>
        </aside>
      </div>
    </form>
  );
}
