import { Check, Play, TriangleAlert } from "lucide-react";
import type { ReactNode } from "react";

import type { RoomItem } from "@/api/client";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { classNames, shuffleLabel } from "@/lib/teacher";
import { cn } from "@/lib/utils";

function DialogIcon({ tone, children }: { tone: "primary" | "danger"; children: ReactNode }) {
  return (
    <span
      aria-hidden="true"
      className={cn(
        "flex size-11 items-center justify-center rounded-full [&_svg]:size-5",
        tone === "primary" ? "bg-primary-50 text-primary-700" : "bg-danger-50 text-danger-600",
      )}
    >
      {children}
    </span>
  );
}

export interface ActivateRoomDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  room: Pick<
    RoomItem,
    "code" | "duration_minutes" | "shuffle_questions" | "shuffle_options" | "target_classes"
  >;
  /** Jumlah soal dan apakah semuanya sudah punya kunci (dari daftar soal). */
  questionCount: number;
  allKeyed: boolean;
  processing?: boolean;
  onConfirm: () => void;
}

/**
 * Konfirmasi aktivasi (desain 06): ringkasan soal, kelas sasaran, durasi,
 * pengacakan, dan Room ID. Bila server menolak (`ROOM_NOT_READY`), pemanggil
 * menutup dialog dan menampilkan `ActivationProblems`.
 */
export function ActivateRoomDialog({
  open,
  onOpenChange,
  room,
  questionCount,
  allKeyed,
  processing = false,
  onConfirm,
}: ActivateRoomDialogProps) {
  const rows: [string, ReactNode][] = [
    [
      "Soal",
      allKeyed
        ? `${questionCount}, semua punya kunci`
        : `${questionCount}, ada yang belum punya kunci`,
    ],
    [
      "Kelas sasaran",
      room.target_classes.length === 0 ? "Tanpa kelas sasaran" : classNames(room.target_classes),
    ],
    ["Durasi", `${room.duration_minutes} menit per siswa`],
    ["Pengacakan", shuffleLabel(room)],
    ["Room ID", <span className="font-mono tracking-widest">{room.code}</span>],
  ];
  return (
    <Dialog open={open} onOpenChange={(o) => (processing ? undefined : onOpenChange(o))}>
      <DialogContent size="md" hideClose={processing}>
        <DialogIcon tone="primary">
          <Play />
        </DialogIcon>
        <DialogHeader>
          <DialogTitle>Aktifkan room?</DialogTitle>
          <DialogDescription>
            Setelah aktif, soal terkunci dan tidak bisa diubah lagi. Siswa yang punya Room ID atau
            link bisa langsung masuk.
          </DialogDescription>
        </DialogHeader>
        <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 rounded-md bg-surface-muted px-4 py-3 text-sm">
          {rows.map(([label, value]) => (
            <div key={label} className="contents">
              <dt className="text-text-muted">{label}</dt>
              <dd className="text-right font-medium text-text">{value}</dd>
            </div>
          ))}
        </dl>
        <DialogFooter>
          <Button
            type="button"
            variant="secondary"
            disabled={processing}
            onClick={() => onOpenChange(false)}
          >
            Batal
          </Button>
          <Button type="button" loading={processing} onClick={onConfirm}>
            {processing ? "Mengaktifkan…" : "Aktifkan room"}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

export interface CloseRoomDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Siswa yang masih mengerjakan (jawaban dikirim otomatis, `room_closed`). */
  running: number;
  /** Siswa kelas sasaran yang belum mulai (menjadi Tidak mengerjakan). */
  notStarted: number;
  processing?: boolean;
  onConfirm: () => void;
}

/** Konfirmasi tutup room (desain 08): `alertdialog` destruktif. */
export function CloseRoomDialog({
  open,
  onOpenChange,
  running,
  notStarted,
  processing = false,
  onConfirm,
}: CloseRoomDialogProps) {
  return (
    <Dialog open={open} onOpenChange={(o) => (processing ? undefined : onOpenChange(o))}>
      <DialogContent role="alertdialog" size="md" hideClose={processing}>
        <DialogIcon tone="danger">
          <TriangleAlert />
        </DialogIcon>
        <DialogHeader>
          <DialogTitle>Tutup room?</DialogTitle>
          <DialogDescription>
            {running > 0
              ? `${running} siswa masih mengerjakan. Jawaban tersimpan mereka langsung dikirim dengan cara submit Room ditutup, lalu nilai tampil ke semua siswa.`
              : "Nilai langsung tampil ke semua siswa."}
          </DialogDescription>
        </DialogHeader>
        <ul className="flex flex-col gap-2 rounded-md bg-surface-muted px-4 py-3 text-sm text-text">
          {notStarted > 0 ? (
            <li className="flex items-start gap-2">
              <Check className="mt-0.5 size-4 shrink-0 text-text-muted" aria-hidden="true" />
              <span>
                {notStarted} siswa yang belum mulai tercatat <b>Tidak mengerjakan</b>.
              </span>
            </li>
          ) : null}
          <li className="flex items-start gap-2">
            <Check className="mt-0.5 size-4 shrink-0 text-text-muted" aria-hidden="true" />
            <span>
              Room yang ditutup tidak bisa diaktifkan lagi. Untuk ujian susulan, duplikat room.
            </span>
          </li>
        </ul>
        <DialogFooter>
          <Button
            type="button"
            variant="secondary"
            disabled={processing}
            onClick={() => onOpenChange(false)}
          >
            Batal
          </Button>
          <Button type="button" variant="danger" loading={processing} onClick={onConfirm}>
            {processing ? "Menutup room…" : "Tutup room"}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
