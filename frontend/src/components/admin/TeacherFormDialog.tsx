import type { TeacherItem } from "@/api/client";

import {
  StaffAccountFormDialog,
  type StaffAccountFormCopy,
  type StaffAccountFormValues,
} from "./StaffAccountFormDialog";

export { WEAK_PASSWORD_MESSAGE } from "./StaffAccountFormDialog";

export type TeacherFormValues = StaffAccountFormValues;

export interface TeacherFormDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Isi → mode ubah (tanpa password); kosong → tambah guru. */
  editing?: TeacherItem | null;
  /** Mengirim ke server; lempar `ApiError` bila ditolak. */
  onSubmit: (values: TeacherFormValues) => Promise<TeacherItem>;
  /** Setelah sukses: akun dari server + password dari state form (ADR-12). */
  onSuccess: (teacher: TeacherItem, values: TeacherFormValues) => void;
}

const TEACHER_COPY: StaffAccountFormCopy = {
  idPrefix: "teacher",
  addTitle: "Tambah guru",
  editTitle: "Ubah guru",
  addSubmit: "Simpan guru",
};

/** Dialog tambah/ubah guru. */
export function TeacherFormDialog(props: TeacherFormDialogProps) {
  return <StaffAccountFormDialog<TeacherItem> {...props} copy={TEACHER_COPY} />;
}
