import { CircleAlert } from "lucide-react";
import { useEffect, useState, type FormEvent } from "react";

import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/lite-dialog";
import { ROOM_CODE_LENGTH, isRoomCodeShape, normalizeRoomCode } from "@/lib/student/room-code";
import { cn } from "@/lib/utils";

export const ADD_ROOM_HINT = "Hanya room yang sedang Aktif yang bisa diawasi.";

export interface AddRoomDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Kode sudah dinormalisasi dan berbentuk valid. */
  onSubmit: (code: string) => void;
  pending?: boolean;
  /** "Room tidak tersedia" dari server. */
  error?: string;
  /** Hapus pesan server saat mengetik ulang. */
  onEdit?: () => void;
  defaultCode?: string;
  /** `bottom`: bottom sheet di HP (DESIGN_SYSTEM 5, `AddRoomDialog`). */
  placement?: "center" | "bottom";
}

/**
 * Pop-up Tambah room (FR-55): Room ID 6 karakter → `GET /monitor/rooms/{code}`.
 * Kosong / mengetik / Room tidak tersedia; di HP tampil sebagai bottom sheet.
 */
export function AddRoomDialog({
  open,
  onOpenChange,
  onSubmit,
  pending = false,
  error,
  onEdit,
  defaultCode = "",
  placement = "center",
}: AddRoomDialogProps) {
  const sheet = placement === "bottom";
  const [code, setCode] = useState(defaultCode);
  const [shapeError, setShapeError] = useState(false);
  useEffect(() => {
    if (open) {
      setCode(defaultCode);
      setShapeError(false);
    }
  }, [open, defaultCode]);
  const message = shapeError ? "Room ID terdiri dari 6 huruf/angka." : error;

  const submit = (e: FormEvent) => {
    e.preventDefault();
    const normalized = normalizeRoomCode(code);
    if (normalized === "") return;
    if (!isRoomCodeShape(normalized)) {
      setShapeError(true);
      return;
    }
    onSubmit(normalized);
  };

  return (
    <Dialog open={open} onOpenChange={(next) => (pending ? undefined : onOpenChange(next))}>
      <DialogContent size="md" placement={placement}>
        <DialogHeader>
          <DialogTitle>Tambah room</DialogTitle>
          <DialogDescription>Masukkan Room ID ujian yang kamu awasi.</DialogDescription>
        </DialogHeader>
        <form onSubmit={submit} noValidate className="flex flex-col gap-4">
          <div className="flex flex-col gap-2">
            <label htmlFor="monitor-room-code" className="text-sm font-semibold text-text">
              Room ID
            </label>
            <input
              id="monitor-room-code"
              value={code}
              autoFocus
              onChange={(e) => {
                setCode(normalizeRoomCode(e.target.value).slice(0, ROOM_CODE_LENGTH));
                setShapeError(false);
                onEdit?.();
              }}
              placeholder="K7M4QX"
              autoComplete="off"
              autoCapitalize="characters"
              spellCheck={false}
              maxLength={ROOM_CODE_LENGTH}
              aria-invalid={message ? true : undefined}
              aria-describedby="monitor-room-code-hint"
              className={cn(
                "rounded-md border bg-surface px-3 font-mono text-xl font-semibold uppercase tracking-widest text-text placeholder:text-text-muted",
                sheet ? "h-14 text-center" : "h-12",
                message ? "border-2 border-danger-600" : "border-neutral-500",
              )}
            />
            {message ? (
              <p
                id="monitor-room-code-hint"
                role="alert"
                className="flex items-center gap-1 text-sm font-medium text-danger-600"
              >
                <CircleAlert className="size-4 shrink-0" aria-hidden="true" />
                {message}
              </p>
            ) : (
              <p id="monitor-room-code-hint" className="text-sm text-text-muted">
                {ADD_ROOM_HINT}
              </p>
            )}
          </div>
          {sheet ? (
            <Button type="submit" size="lg" loading={pending} className="w-full">
              Tambah
            </Button>
          ) : (
            <div className="flex justify-end gap-2">
              <Button
                type="button"
                variant="secondary"
                disabled={pending}
                onClick={() => onOpenChange(false)}
              >
                Batal
              </Button>
              <Button type="submit" loading={pending}>
                Tambah
              </Button>
            </div>
          )}
        </form>
      </DialogContent>
    </Dialog>
  );
}
