import { Button } from "@/components/ui/button";
import { AI_SAVE_NEED_ONE, savedRange } from "@/lib/teacher";

export interface ReviewSaveBarProps {
  /** Draf Diterima + Diubah. */
  acceptedCount: number;
  /** Nomor soal pertama yang akan ditambahkan (jumlah soal room + 1). */
  startNumber: number;
  /** Alasan Simpan nonaktif selain "belum ada yang diterima" (room terkunci, melebihi kapasitas). */
  disabledReason?: string;
  saving?: boolean;
  onSave: () => void;
}

/**
 * Bar simpan yang menempel di bawah layar tinjauan (frame 6A). State: belum
 * ada yang diterima, n diterima, menyimpan, room terkunci, melebihi kapasitas.
 */
export function ReviewSaveBar({
  acceptedCount,
  startNumber,
  disabledReason,
  saving = false,
  onSave,
}: ReviewSaveBarProps) {
  const none = acceptedCount === 0;
  const note =
    disabledReason ??
    (none
      ? AI_SAVE_NEED_ONE
      : `${acceptedCount} soal ditambahkan di akhir daftar (${savedRange(startNumber, acceptedCount)}). Draf yang belum diterima tidak ikut disimpan.`);
  return (
    <div className="sticky bottom-0 z-10 -mx-4 flex flex-col gap-3 border-t border-border bg-surface px-4 py-3 shadow-card sm:flex-row sm:items-center sm:justify-between lg:mx-0 lg:rounded-lg lg:border">
      <p id="review-save-note" className="text-sm text-text-muted" aria-live="polite">
        {note}
      </p>
      <Button
        type="button"
        className="shrink-0"
        disabled={none || Boolean(disabledReason)}
        loading={saving}
        aria-describedby="review-save-note"
        onClick={onSave}
      >
        {none ? "Simpan ke room" : `Simpan ke room · ${acceptedCount} soal`}
      </Button>
    </div>
  );
}
