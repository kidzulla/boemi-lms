import { TriangleAlert } from "lucide-react";

import { cn } from "@/lib/utils";

import { Button } from "./button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "./lite-dialog";

/** Kalimat PRD 8.1 untuk peringatan tepat sebelum batas. */
export const FOCUS_WARNING_MESSAGE =
  "Kamu meninggalkan halaman ujian. Jika terjadi sekali lagi, jawabanmu akan langsung dikirim.";

/** Peringatan di bawah batas room, bukan yang terakhir (S15, ADR-19). */
// eslint-disable-next-line react-refresh/only-export-components
export function focusWarningMessage(count: number, limit: number): string {
  return `Kamu meninggalkan halaman ujian. Pelanggaran ${count} dari ${limit}. Jika mencapai ${limit}, jawabanmu langsung dikirim.`;
}

export interface FocusWarningProps {
  open: boolean;
  /** Siswa menutup peringatan ("Lanjutkan ujian"). */
  onClose: () => void;
  /** Laporan masih dikirim (offline): tampilkan catatan, tombol tetap aktif. */
  reporting?: boolean;
  /** Hitungan pelanggaran menuju batas room. */
  count?: number;
  /** Batas pelanggaran room (2–10, ADR-19). */
  limit?: number;
}

/**
 * Peringatan pelanggaran fokus (docs/DESIGN_SYSTEM.md 6–7, PRD 8.1): dialog
 * yang harus ditutup, `alertdialog`, `aria-live="assertive"`. Varian biasa
 * menampilkan hitungan terhadap batas room; varian terakhir (satu
 * pelanggaran lagi mengirim jawaban) berwarna danger dengan kalimat PRD.
 * Timer tetap berjalan di belakangnya.
 */
export function FocusWarning({
  open,
  onClose,
  reporting = false,
  count = 1,
  limit = 2,
}: FocusWarningProps) {
  const last = count + 1 >= limit;
  return (
    <Dialog open={open} onOpenChange={(next) => (next ? undefined : onClose())}>
      <DialogContent role="alertdialog" hideClose size="sm" aria-live="assertive">
        <div className="flex items-center justify-between gap-3">
          <span
            aria-hidden="true"
            className={cn(
              "flex size-10 items-center justify-center rounded-full",
              last ? "bg-danger-50 text-danger-600" : "bg-warning-50 text-warning-600",
            )}
          >
            <TriangleAlert className="size-5" />
          </span>
          <span
            className={cn(
              "rounded-sm px-2 py-0.5 text-sm font-semibold tabular-nums",
              last ? "bg-danger-50 text-danger-600" : "bg-warning-50 text-warning-600",
            )}
          >
            Pelanggaran {count} dari {limit}
          </span>
        </div>
        <DialogTitle className="text-xl font-bold">
          {last ? "Peringatan terakhir" : "Peringatan mode fokus"}
        </DialogTitle>
        <DialogDescription className="text-base text-text">
          {last ? FOCUS_WARNING_MESSAGE : focusWarningMessage(count, limit)}
        </DialogDescription>
        <p className="text-sm text-text-muted">
          Waktu tetap berjalan selama peringatan ini terbuka.
        </p>
        {reporting ? (
          <p className="text-sm text-text-muted" role="status">
            Koneksi terputus. Pelanggaran akan dilaporkan saat tersambung.
          </p>
        ) : null}
        <Button
          type="button"
          size="lg"
          className="w-full lg:ml-auto lg:w-auto"
          onClick={onClose}
          autoFocus
        >
          Lanjutkan ujian
        </Button>
      </DialogContent>
    </Dialog>
  );
}

/** Ekspor default untuk `React.lazy` di halaman ujian (anggaran ukuran, docs/TRD.md 8). */
export default FocusWarning;
