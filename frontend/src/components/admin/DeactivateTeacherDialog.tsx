import { useQuery } from "@tanstack/react-query";
import { TriangleAlert } from "lucide-react";

import type { TeacherItem } from "@/api/client";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { teacherQueryOptions } from "@/lib/admin/queries";

export interface DeactivateTeacherDialogProps {
  teacher: TeacherItem | null;
  onOpenChange: (open: boolean) => void;
  processing?: boolean;
  /** `closeRooms` true bila dialog room aktif dikonfirmasi. */
  onConfirm: (teacher: TeacherItem, closeRooms: boolean) => void;
}

const NOTE = "Akun tidak bisa login, riwayat dan nilai tetap tersimpan.";

/**
 * Nonaktifkan guru (docs/TRD.md 6.10): tanpa room aktif → konfirmasi biasa;
 * dengan room aktif → `alertdialog` yang menjelaskan room akan ditutup.
 */
export function DeactivateTeacherDialog({
  teacher,
  onOpenChange,
  processing = false,
  onConfirm,
}: DeactivateTeacherDialogProps) {
  const detail = useQuery({ ...teacherQueryOptions(teacher?.id ?? ""), enabled: teacher !== null });
  const open = teacher !== null;
  const rooms = detail.data?.active_rooms_detail ?? [];

  if (!teacher) return null;

  if (detail.isPending || rooms.length === 0) {
    return (
      <ConfirmDialog
        open={open}
        onOpenChange={onOpenChange}
        title={`Nonaktifkan ${teacher.full_name}?`}
        description={NOTE}
        confirmLabel="Nonaktifkan"
        destructive
        processing={processing || detail.isPending}
        onConfirm={() => onConfirm(teacher, false)}
      />
    );
  }

  return (
    <Dialog open={open} onOpenChange={(next) => (processing ? undefined : onOpenChange(next))}>
      <DialogContent role="alertdialog" hideClose size="md">
        <DialogHeader>
          <div className="flex items-start gap-3">
            <TriangleAlert className="mt-0.5 size-5 shrink-0 text-warning-600" aria-hidden="true" />
            <div className="flex flex-col gap-1">
              <DialogTitle>Nonaktifkan {teacher.full_name}?</DialogTitle>
              <DialogDescription>
                {`Guru ini masih punya ${rooms.length} room aktif. Room tersebut akan ditutup dan jawaban siswa dikirim. Lanjutkan?`}
              </DialogDescription>
            </div>
          </div>
        </DialogHeader>
        <ul className="flex flex-col divide-y divide-border rounded-md border border-border text-sm">
          {rooms.map((room) => (
            <li key={room.id} className="flex items-center justify-between gap-3 px-3 py-2">
              <span className="min-w-0 truncate font-medium text-text">{room.title}</span>
              <span className="shrink-0 tabular-nums text-text-muted">
                {room.expected === null || room.expected === undefined
                  ? `${room.submitted} sudah mengirim`
                  : `${room.submitted} dari ${room.expected} mengirim`}
              </span>
            </li>
          ))}
        </ul>
        <p className="text-sm text-text-muted">{NOTE}</p>
        <DialogFooter>
          <Button
            type="button"
            variant="secondary"
            disabled={processing}
            onClick={() => onOpenChange(false)}
          >
            Batal
          </Button>
          <Button
            type="button"
            variant="danger"
            loading={processing}
            onClick={() => onConfirm(teacher, true)}
          >
            Tutup room dan nonaktifkan
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
