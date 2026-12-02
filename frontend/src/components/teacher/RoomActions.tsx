import { Copy, Play, RotateCcw, Square } from "lucide-react";

import type { RoomItem } from "@/api/client";
import { Button } from "@/components/ui/button";

export type RoomAction = "activate" | "deactivate" | "close" | "duplicate";

export interface RoomActionsProps {
  room: Pick<RoomItem, "status" | "progress" | "question_count">;
  /** Aksi yang sedang diproses: tombolnya loading, yang lain disabled. */
  processing?: RoomAction | null;
  onAction: (action: RoomAction) => void;
}

export const HAS_ATTEMPTS_TITLE =
  "Sudah ada siswa yang mengerjakan; tutup room atau duplikat untuk mengubah soal";
export const NO_QUESTIONS_TITLE = "Tambahkan minimal satu soal dulu";

/**
 * Tombol status room di ringkasan (FR-05–FR-10): Aktifkan (Draf),
 * Nonaktifkan + Tutup (Aktif), Duplikat (semua status).
 */
export function RoomActions({ room, processing = null, onAction }: RoomActionsProps) {
  const busy = processing !== null;
  const hasAttempts = room.progress.started > 0;
  return (
    <>
      {room.status === "draft" ? (
        <Button
          type="button"
          disabled={busy || room.question_count === 0}
          loading={processing === "activate"}
          title={room.question_count === 0 ? NO_QUESTIONS_TITLE : undefined}
          onClick={() => onAction("activate")}
        >
          <Play aria-hidden="true" />
          Aktifkan
        </Button>
      ) : null}
      {room.status === "active" ? (
        <>
          <Button
            type="button"
            variant="secondary"
            disabled={busy || hasAttempts}
            loading={processing === "deactivate"}
            title={hasAttempts ? HAS_ATTEMPTS_TITLE : undefined}
            onClick={() => onAction("deactivate")}
          >
            <RotateCcw aria-hidden="true" />
            Nonaktifkan
          </Button>
          <Button
            type="button"
            variant="danger"
            disabled={busy}
            loading={processing === "close"}
            onClick={() => onAction("close")}
          >
            <Square aria-hidden="true" />
            Tutup room
          </Button>
        </>
      ) : null}
      <Button
        type="button"
        variant="secondary"
        disabled={busy}
        loading={processing === "duplicate"}
        onClick={() => onAction("duplicate")}
      >
        <Copy aria-hidden="true" />
        Duplikat
      </Button>
    </>
  );
}
