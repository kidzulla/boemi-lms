import { ConfirmDialog } from "@/components/ui/confirm-dialog";

export interface RemoveRoomDialogProps {
  /** Room yang akan dihapus dari daftar; `null` = tertutup. */
  room: { code: string; title?: string | null } | null;
  onOpenChange: (open: boolean) => void;
  onConfirm: (code: string) => void;
}

/**
 * Konfirmasi "Berhenti mengawasi room ini?" (FR-55): hanya menghapus room
 * dari daftar di perangkat ini, ujian tetap berjalan.
 */
export function RemoveRoomDialog({ room, onOpenChange, onConfirm }: RemoveRoomDialogProps) {
  return (
    <ConfirmDialog
      open={room !== null}
      onOpenChange={onOpenChange}
      role="alertdialog"
      destructive
      title="Berhenti mengawasi room ini?"
      description={
        room ? (
          <>
            <b className="font-mono font-semibold text-text">{room.code}</b>
            {room.title ? ` · ${room.title}` : ""} akan dihapus dari daftar kamu, dan siswanya tidak
            tampil lagi<span className="hidden md:inline"> di tabel</span>. Ujian tetap berjalan;
            kamu bisa menambahkannya lagi dengan Room ID yang sama.
          </>
        ) : null
      }
      confirmLabel="Berhenti mengawasi"
      onConfirm={() => {
        if (room) onConfirm(room.code);
      }}
    />
  );
}
