import { Link } from "@tanstack/react-router";

import type { StudentHistoryItem } from "@/api/client";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/lite-dialog";
import { HistoryStatusBadge } from "@/components/ui/status-badge";
import { historyCaption } from "@/lib/student/format";

/** docs/DESIGN_SYSTEM.md 7: riwayat, nilai belum ada. */
export const WAITING_RESULT_MESSAGE = "Nilai akan tampil setelah guru menutup ujian.";

export interface WaitingResultDialogProps {
  /** Baris riwayat berstatus Menunggu hasil; `null` = tertutup. */
  item: StudentHistoryItem | null;
  onClose: () => void;
}

/**
 * Dialog "Menunggu hasil" di atas beranda (desain MenungguHasil): badge,
 * nama ujian, mapel · guru · tanggal, pesan standar, Tutup. Attempt yang
 * masih berjalan mendapat tombol Lanjutkan. Tidak pernah memuat nilai.
 */
export function WaitingResultDialog({ item, onClose }: WaitingResultDialogProps) {
  const inProgress = item?.result.status === "waiting_result" && item.result.in_progress;
  return (
    <Dialog open={item !== null} onOpenChange={(open) => (open ? undefined : onClose())}>
      <DialogContent hideClose size="sm">
        {item ? (
          <>
            <div className="flex flex-col items-start gap-2">
              <HistoryStatusBadge status="waiting_result" />
              <DialogTitle className="text-xl font-bold">{item.title}</DialogTitle>
              <p className="text-sm text-text-muted">{historyCaption(item)}</p>
            </div>
            <DialogDescription className="text-base text-text">
              {WAITING_RESULT_MESSAGE}
            </DialogDescription>
            <div className="flex flex-col gap-2 lg:flex-row lg:justify-end">
              {inProgress ? (
                <Button asChild size="lg" className="lg:order-last">
                  <Link to="/siswa/ujian/$code" params={{ code: item.code }}>
                    Lanjutkan
                  </Link>
                </Button>
              ) : null}
              <Button type="button" variant="secondary" size="lg" onClick={onClose}>
                Tutup
              </Button>
            </div>
          </>
        ) : null}
      </DialogContent>
    </Dialog>
  );
}
