import type { ProctorItem } from "@/api/client";

import {
  StaffAccountFormDialog,
  type StaffAccountFormCopy,
  type StaffAccountFormValues,
} from "./StaffAccountFormDialog";

export type ProctorFormValues = StaffAccountFormValues;

export interface ProctorFormDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Isi → mode ubah (tanpa password); kosong → tambah pengawas. */
  editing?: ProctorItem | null;
  /** Mengirim ke server; lempar `ApiError` bila ditolak. */
  onSubmit: (values: ProctorFormValues) => Promise<ProctorItem>;
  /** Setelah sukses: akun dari server + password dari state form (ADR-12). */
  onSuccess: (proctor: ProctorItem, values: ProctorFormValues) => void;
}

const PROCTOR_COPY: StaffAccountFormCopy = {
  idPrefix: "proctor",
  addTitle: "Tambah pengawas",
  editTitle: "Ubah pengawas",
  addDescription:
    "Pengawas login dengan username dan password ini, lalu memantau ujian lewat Room ID.",
  addSubmit: "Simpan pengawas",
};

/** Dialog tambah/ubah pengawas (S10, FR-54; desain S2). */
export function ProctorFormDialog(props: ProctorFormDialogProps) {
  return <StaffAccountFormDialog<ProctorItem> {...props} copy={PROCTOR_COPY} />;
}
