import { useEffect, useRef, useState, type FormEvent } from "react";

import { ApiError, errorMessage, type CreateStudentRequest, type StudentItem } from "@/api/client";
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
import { Select, type SelectOption } from "@/components/ui/select";
import { TextField } from "@/components/ui/text-field";
import { fieldErrors, firstErrorField } from "@/lib/admin/errors";
import { suggestUsername } from "@/lib/admin/format";

/** NISN di form selalu string; kosong = belum diketahui (dikirim `null` saat tambah). */
export type StudentFormValues = Omit<CreateStudentRequest, "nisn"> & { nisn: string };

export interface StudentFormDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Kelas aktif untuk pilihan; kosong → dialog "Buat kelas dulu". */
  classes: SelectOption[];
  /** Kelas awal untuk form tambah (filter kelas aktif). */
  defaultClassId?: string;
  /** Isi → mode ubah (tanpa password, bisa pindah kelas). */
  editing?: StudentItem | null;
  onSubmit: (values: StudentFormValues) => Promise<StudentItem>;
  onSuccess: (student: StudentItem, values: StudentFormValues) => void;
  /** Ke /admin/kelas dari dialog "Buat kelas dulu". */
  onCreateClass: () => void;
}

const FIELD_ORDER = ["full_name", "nisn", "class_id", "username", "password"] as const;
type Field = (typeof FIELD_ORDER)[number];
const MIN_PASSWORD = 8;
export const WEAK_PASSWORD_MESSAGE = "Password minimal 8 karakter.";
const NISN_RE = /^\d{10}$/;

const empty = (classId: string): StudentFormValues => ({
  full_name: "",
  nisn: "",
  class_id: classId,
  username: "",
  password: "",
});

/** Dialog tambah/ubah siswa (FR-44). Tanpa kelas aktif, menawarkan buat kelas dulu. */
export function StudentFormDialog({
  open,
  onOpenChange,
  classes,
  defaultClassId,
  editing,
  onSubmit,
  onSuccess,
  onCreateClass,
}: StudentFormDialogProps) {
  const [values, setValues] = useState<StudentFormValues>(() => empty(defaultClassId ?? ""));
  const [errors, setErrors] = useState<Partial<Record<Field, string>>>({});
  const [formError, setFormError] = useState<string | undefined>();
  const [pending, setPending] = useState(false);
  const [usernameTouched, setUsernameTouched] = useState(false);
  const refs = useRef<Partial<Record<Field, HTMLInputElement | HTMLButtonElement | null>>>({});

  useEffect(() => {
    if (!open) return;
    setValues(
      editing
        ? {
            full_name: editing.full_name,
            nisn: editing.nisn ?? "",
            class_id: editing.class_id,
            username: editing.username,
            password: "",
          }
        : empty(defaultClassId ?? classes[0]?.value ?? ""),
    );
    setErrors({});
    setFormError(undefined);
    setUsernameTouched(Boolean(editing));
  }, [open, editing, defaultClassId, classes]);

  const isEdit = Boolean(editing);
  const noClass = classes.length === 0;

  const setField = (key: Field, value: string) => {
    setValues((v) => {
      const next = { ...v, [key]: value };
      if (key === "full_name" && !usernameTouched) next.username = suggestUsername(value);
      return next;
    });
    setErrors((e) => ({ ...e, [key]: undefined }));
  };

  const focusField = (field: Field | null) => {
    if (!field) return;
    if (field === "class_id") document.getElementById("student-class")?.focus();
    else refs.current[field]?.focus();
  };

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    const local: Partial<Record<Field, string>> = {};
    if (values.full_name.trim() === "") local.full_name = "Wajib diisi";
    const nisn = values.nisn.trim();
    if (nisn !== "" && !NISN_RE.test(nisn)) local.nisn = "NISN harus 10 angka.";
    if (values.class_id === "") local.class_id = "Pilih kelas";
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
    const payload: StudentFormValues = {
      full_name: values.full_name.trim(),
      nisn: values.nisn.trim(),
      class_id: values.class_id,
      username: values.username.trim(),
      password: values.password,
    };
    try {
      const student = await onSubmit(payload);
      onSuccess(student, payload);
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

  if (noClass && !isEdit) {
    return (
      <Dialog open={open} onOpenChange={onOpenChange}>
        <DialogContent size="sm">
          <DialogHeader>
            <DialogTitle>Buat kelas dulu</DialogTitle>
            <DialogDescription>
              Setiap siswa harus masuk satu kelas. Belum ada kelas aktif di sekolah ini.
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button type="button" variant="secondary" onClick={() => onOpenChange(false)}>
              Nanti
            </Button>
            <Button type="button" onClick={onCreateClass}>
              Buat kelas
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    );
  }

  return (
    <Dialog open={open} onOpenChange={(next) => (pending ? undefined : onOpenChange(next))}>
      <DialogContent>
        <form onSubmit={submit} noValidate className="flex flex-col gap-4">
          <DialogHeader>
            <DialogTitle>{isEdit ? "Ubah siswa" : "Tambah siswa"}</DialogTitle>
          </DialogHeader>
          {formError ? (
            <p role="alert" className="rounded-md bg-danger-50 px-3 py-2 text-sm text-danger-600">
              {formError}
            </p>
          ) : null}
          <TextField
            id="student-full-name"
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
            id="student-nisn"
            label="NISN (opsional)"
            ref={(el) => {
              refs.current.nisn = el;
            }}
            value={values.nisn}
            onChange={(e) => setField("nisn", e.target.value)}
            error={errors.nisn}
            hint="10 angka. Boleh dikosongkan dan diisi nanti."
            inputMode="numeric"
            maxLength={10}
            autoComplete="off"
            className="font-mono"
          />
          <Select
            id="student-class"
            label="Kelas"
            value={values.class_id || undefined}
            onValueChange={(v) => setField("class_id", v)}
            options={classes}
            placeholder="Pilih kelas"
            error={errors.class_id}
            hint={
              isEdit
                ? "Pindah kelas: hasil ujian lama tetap tercatat dengan kelas saat mengerjakan."
                : undefined
            }
          />
          <TextField
            id="student-username"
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
              id="student-password"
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
              {isEdit ? "Simpan" : "Simpan siswa"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
