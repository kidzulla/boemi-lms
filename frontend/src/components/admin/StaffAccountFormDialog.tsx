import { useEffect, useRef, useState, type FormEvent } from "react";

import { ApiError, errorMessage, type CreateTeacherRequest } from "@/api/client";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { PasswordField } from "@/components/ui/password-field";
import { TextField } from "@/components/ui/text-field";
import { fieldErrors, firstErrorField } from "@/lib/admin/errors";
import { suggestUsername } from "@/lib/admin/format";

/** Isian akun guru/pengawas (sama bentuknya: nama, username, password). */
export type StaffAccountFormValues = CreateTeacherRequest;

/** Akun minimal yang bisa diubah lewat form ini. */
export interface StaffAccount {
  id: string;
  full_name: string;
  username: string;
}

/** Teks per jenis akun (docs/DESIGN_SYSTEM.md 5.1). */
export interface StaffAccountFormCopy {
  /** Awalan id input, mis. `teacher` → `teacher-full-name`. */
  idPrefix: string;
  addTitle: string;
  editTitle: string;
  /** Kalimat di bawah judul saat menambah; opsional. */
  addDescription?: string;
  addSubmit: string;
}

export interface StaffAccountFormDialogProps<T extends StaffAccount> {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  copy: StaffAccountFormCopy;
  /** Isi → mode ubah (tanpa password); kosong → tambah akun. */
  editing?: T | null;
  /** Mengirim ke server; lempar `ApiError` bila ditolak. */
  onSubmit: (values: StaffAccountFormValues) => Promise<T>;
  /** Setelah sukses: akun dari server + password dari state form (ADR-12). */
  onSuccess: (account: T, values: StaffAccountFormValues) => void;
}

const FIELD_ORDER = ["full_name", "username", "password"] as const;
type Field = (typeof FIELD_ORDER)[number];
const MIN_PASSWORD = 8;
export const WEAK_PASSWORD_MESSAGE = "Password minimal 8 karakter.";

const EMPTY: StaffAccountFormValues = { full_name: "", username: "", password: "" };

/**
 * Dialog tambah/ubah akun guru atau pengawas (ADR-12). Username diusulkan dari
 * nama sampai diubah manual; password tampil sejak awal.
 */
export function StaffAccountFormDialog<T extends StaffAccount>({
  open,
  onOpenChange,
  copy,
  editing,
  onSubmit,
  onSuccess,
}: StaffAccountFormDialogProps<T>) {
  const [values, setValues] = useState<StaffAccountFormValues>(EMPTY);
  const [errors, setErrors] = useState<Partial<Record<Field, string>>>({});
  const [formError, setFormError] = useState<string | undefined>();
  const [pending, setPending] = useState(false);
  const [usernameTouched, setUsernameTouched] = useState(false);
  const refs = useRef<Record<Field, HTMLInputElement | null>>({
    full_name: null,
    username: null,
    password: null,
  });

  useEffect(() => {
    if (!open) return;
    setValues(
      editing ? { full_name: editing.full_name, username: editing.username, password: "" } : EMPTY,
    );
    setErrors({});
    setFormError(undefined);
    setUsernameTouched(Boolean(editing));
  }, [open, editing]);

  const isEdit = Boolean(editing);

  const setField = (key: Field, value: string) => {
    setValues((v) => {
      const next = { ...v, [key]: value };
      if (key === "full_name" && !usernameTouched) next.username = suggestUsername(value);
      return next;
    });
    setErrors((e) => ({ ...e, [key]: undefined }));
  };

  const focusField = (field: Field | null) => {
    if (field) refs.current[field]?.focus();
  };

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    const local: Partial<Record<Field, string>> = {};
    if (values.full_name.trim() === "") local.full_name = "Wajib diisi";
    if (values.username.trim() === "") local.username = "Wajib diisi";
    if (!isEdit && [...values.password].length < MIN_PASSWORD)
      local.password = WEAK_PASSWORD_MESSAGE;
    if (Object.keys(local).length > 0) {
      setErrors(local);
      focusField(firstErrorField(local, FIELD_ORDER) as Field | null);
      return;
    }
    setPending(true);
    setFormError(undefined);
    const payload: StaffAccountFormValues = {
      full_name: values.full_name.trim(),
      username: values.username.trim(),
      password: values.password,
    };
    try {
      const account = await onSubmit(payload);
      onSuccess(account, payload);
    } catch (err) {
      if (err instanceof ApiError && err.code === "WEAK_PASSWORD") {
        setErrors({ password: WEAK_PASSWORD_MESSAGE });
        focusField("password");
      } else if (err instanceof ApiError && err.code === "VALIDATION_ERROR") {
        const mapped = fieldErrors(err) as Partial<Record<Field, string>>;
        setErrors(mapped);
        focusField(firstErrorField(mapped, FIELD_ORDER) as Field | null);
        if (Object.keys(mapped).length === 0) setFormError(err.message);
      } else {
        setFormError(errorMessage(err));
      }
    } finally {
      setPending(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={(next) => (pending ? undefined : onOpenChange(next))}>
      <DialogContent>
        <form onSubmit={submit} noValidate className="flex flex-col gap-4">
          <DialogHeader>
            <DialogTitle>{isEdit ? copy.editTitle : copy.addTitle}</DialogTitle>
            {!isEdit && copy.addDescription ? (
              <DialogDescription>{copy.addDescription}</DialogDescription>
            ) : null}
          </DialogHeader>
          {formError ? (
            <p role="alert" className="rounded-md bg-danger-50 px-3 py-2 text-sm text-danger-600">
              {formError}
            </p>
          ) : null}
          <TextField
            id={`${copy.idPrefix}-full-name`}
            label="Nama lengkap"
            ref={(el) => {
              refs.current.full_name = el;
            }}
            value={values.full_name}
            onChange={(e) => setField("full_name", e.target.value)}
            error={errors.full_name}
            maxLength={100}
            autoComplete="off"
            autoFocus
          />
          <TextField
            id={`${copy.idPrefix}-username`}
            label="Username"
            ref={(el) => {
              refs.current.username = el;
            }}
            value={values.username}
            onChange={(e) => {
              setUsernameTouched(true);
              setField("username", e.target.value);
            }}
            error={errors.username}
            hint="Dipakai untuk login. Huruf kecil, angka, titik."
            autoCapitalize="none"
            autoComplete="off"
            maxLength={32}
            className="font-mono"
          />
          {isEdit ? null : (
            <PasswordField
              id={`${copy.idPrefix}-password`}
              label="Password"
              ref={(el) => {
                refs.current.password = el;
              }}
              value={values.password}
              onChange={(e) => setField("password", e.target.value)}
              error={errors.password}
              hint="Minimal 8 karakter."
              initiallyVisible
              autoComplete="new-password"
            />
          )}
          <DialogFooter>
            <Button
              type="button"
              variant="secondary"
              disabled={pending}
              onClick={() => onOpenChange(false)}
            >
              Batal
            </Button>
            <Button type="submit" loading={pending}>
              {isEdit ? "Simpan" : copy.addSubmit}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
