import { useEffect, useState } from "react";

import type { ProgressRow } from "@/api/client";
import { Banner } from "@/components/ui/banner";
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
import { NumberStepper } from "@/components/ui/number-stepper";
import { FOCUS_LIMIT_MAX } from "@/lib/teacher";

export interface RaiseFocusLimitDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Batas room saat ini; batas baru tidak bisa lebih kecil (ADR-19). */
  current: number;
  processing?: boolean;
  onConfirm: (limit: number) => void;
}

/**
 * Naikkan batas pelanggaran fokus saat room Aktif (FR-69): stepper tidak
 * bisa turun di bawah batas sekarang. State: default, tidak berubah (tombol
 * simpan nonaktif), memproses, sudah maksimum.
 */
export function RaiseFocusLimitDialog({
  open,
  onOpenChange,
  current,
  processing = false,
  onConfirm,
}: RaiseFocusLimitDialogProps) {
  const atMax = current >= FOCUS_LIMIT_MAX;
  const [limit, setLimit] = useState(current);
  useEffect(() => {
    if (open) setLimit(Math.min(FOCUS_LIMIT_MAX, current + 1));
  }, [open, current]);
  return (
    <Dialog open={open} onOpenChange={(next) => (processing ? undefined : onOpenChange(next))}>
      <DialogContent hideClose={processing} size="sm">
        <DialogHeader>
          <DialogTitle>Naikkan batas pelanggaran?</DialogTitle>
          <DialogDescription>
            Berlaku langsung untuk siswa yang sedang mengerjakan. Setelah room aktif, batas hanya
            bisa dinaikkan.
          </DialogDescription>
        </DialogHeader>
        <div className="flex items-center justify-between gap-4">
          <span className="flex flex-col gap-0.5">
            <span className="text-sm font-medium text-text">Batas baru</span>
            <span id="raise-limit-current" className="text-xs text-text-muted">
              {atMax ? `Batas sudah maksimum (${FOCUS_LIMIT_MAX})` : `Batas sekarang ${current}`}
            </span>
          </span>
          <NumberStepper
            id="raise-limit"
            label="Batas baru"
            value={limit}
            onChange={setLimit}
            min={current}
            max={FOCUS_LIMIT_MAX}
            disabled={processing || atMax}
            describedBy="raise-limit-current"
          />
        </div>
        <Banner variant="info">
          Siswa yang ujiannya sudah terkirim karena pelanggaran tidak ikut terbuka. Pakai Amnesti di
          tab Progres.
        </Banner>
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
            loading={processing}
            disabled={limit === current}
            onClick={() => onConfirm(limit)}
          >
            Naikkan menjadi {limit}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

function Summary({ rows }: { rows: [string, string][] }) {
  return (
    <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 rounded-md border border-border bg-surface-muted p-3 text-sm">
      {rows.map(([label, value]) => (
        <div key={label} className="contents">
          <dt className="text-text-muted">{label}</dt>
          <dd className="text-right font-medium tabular-nums text-text">{value}</dd>
        </div>
      ))}
    </dl>
  );
}

export interface AmnestyDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Siswa yang diberi amnesti; `null` saat dialog tertutup. */
  row: Pick<ProgressRow, "full_name" | "status" | "active_violation_count"> | null;
  /** Batas pelanggaran room. */
  limit: number;
  roomCode: string;
  /** Sisa waktu siswa ("31:05") untuk ujian yang dibuka kembali. */
  remaining: string;
  processing?: boolean;
  onConfirm: () => void;
}

/**
 * Konfirmasi amnesti (FR-71, FR-72). Dua isi: siswa masih mengerjakan
 * (hitungan kembali 0) dan ujian yang sudah terkirim karena pelanggaran
 * fokus (dibuka kembali, waktu tidak ditambah). State: memproses.
 */
export function AmnestyDialog({
  open,
  onOpenChange,
  row,
  limit,
  roomCode,
  remaining,
  processing = false,
  onConfirm,
}: AmnestyDialogProps) {
  const name = row?.full_name ?? "";
  const active = row?.active_violation_count ?? 0;
  const reopen = row?.status === "submitted";
  return (
    <ConfirmDialog
      open={open}
      onOpenChange={onOpenChange}
      title={`Beri amnesti ke ${name}?`}
      description={
        reopen
          ? `Ujian ${name} dibuka kembali dengan jawaban yang sudah tersimpan dan sisa waktu ${remaining}. Waktu tidak ditambah.`
          : "Hitungan pelanggaran kembali ke 0. Riwayat pelanggaran tetap tercatat di rekap."
      }
      confirmLabel={reopen ? "Buka kembali ujian" : "Beri amnesti"}
      processing={processing}
      onConfirm={onConfirm}
    >
      {reopen ? (
        <>
          <Summary
            rows={[
              ["Sisa waktu", remaining],
              ["Hitungan pelanggaran", `${active} dari ${limit} → 0 dari ${limit}`],
            ]}
          />
          <Banner variant="warning">
            Minta {name} masuk lagi lewat Room ID{" "}
            <b className="font-mono font-semibold text-text">{roomCode}</b>. Halaman siswa tidak
            terbuka sendiri.
          </Banner>
        </>
      ) : (
        <Summary
          rows={[
            ["Hitungan sekarang", `${active} dari ${limit}`],
            ["Setelah amnesti", `0 dari ${limit}`],
          ]}
        />
      )}
    </ConfirmDialog>
  );
}
