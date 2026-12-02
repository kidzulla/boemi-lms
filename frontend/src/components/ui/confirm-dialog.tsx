import type { ReactNode } from "react";

import { Button } from "./button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "./dialog";

export interface ConfirmDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  description?: ReactNode;
  /** Isi tambahan di antara deskripsi dan footer (daftar room, banner, dsb.). */
  children?: ReactNode;
  confirmLabel: string;
  cancelLabel?: string;
  /** Aksi destruktif: tombol danger. */
  destructive?: boolean;
  /** Sedang memproses: tombol loading dan semuanya disabled. */
  processing?: boolean;
  onConfirm: () => void;
  /** `alertdialog` untuk konfirmasi yang memaksa pilihan (mis. tutup room). */
  role?: "dialog" | "alertdialog";
}

/** Konfirmasi dua tombol rata kanan (docs/DESIGN_SYSTEM.md 5): default, destruktif, memproses. */
export function ConfirmDialog({
  open,
  onOpenChange,
  title,
  description,
  children,
  confirmLabel,
  cancelLabel = "Batal",
  destructive = false,
  processing = false,
  onConfirm,
  role = "dialog",
}: ConfirmDialogProps) {
  return (
    <Dialog open={open} onOpenChange={(next) => (processing ? undefined : onOpenChange(next))}>
      <DialogContent role={role} hideClose={processing} size="sm">
        <DialogHeader>
          <DialogTitle>{title}</DialogTitle>
          {description ? <DialogDescription>{description}</DialogDescription> : null}
        </DialogHeader>
        {children}
        <DialogFooter>
          <Button
            type="button"
            variant="secondary"
            disabled={processing}
            onClick={() => onOpenChange(false)}
          >
            {cancelLabel}
          </Button>
          <Button
            type="button"
            variant={destructive ? "danger" : "primary"}
            loading={processing}
            onClick={onConfirm}
          >
            {confirmLabel}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
