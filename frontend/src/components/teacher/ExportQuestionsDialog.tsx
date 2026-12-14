import { FileDown } from "lucide-react";
import { useId, useState } from "react";

import { Banner } from "@/components/ui/banner";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { SegmentedControl } from "@/components/ui/segmented-control";
import type { ExportFormat, ExportOptions, SheetColumns } from "@/lib/teacher/export";

/** Microcopy: docs/DESIGN_SYSTEM.md 7, "Ekspor soal (S21)". */
export const EXPORT_BUTTON_LABEL = "Ekspor soal";
export const EXPORT_EMPTY_MESSAGE = "Belum ada soal untuk diekspor.";
export const EXPORT_FAILED_MESSAGE = "Soal gagal diekspor. Coba lagi.";
export const EXPORT_IMAGE_FAILED_MESSAGE =
  "Gambar soal gagal dimuat. Periksa koneksi, lalu coba lagi.";

const FORMAT_HINT: Record<ExportFormat, string> = {
  pdf: "Siap cetak, tampilan sama di semua perangkat.",
  docx: "Bisa disunting dulu di Word, WPS, atau Google Docs.",
};
const TWO_COLUMN_HINT = "Hemat kertas, cocok untuk soal pendek.";

type ColumnChoice = "1" | "2";

export interface ExportQuestionsDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /**
   * Tempat teks yang belum bisa dicetak huruf PDF, mis. "soal nomor 3, 7"
   * (FR-113). `null`: PDF tersedia.
   */
  pdfBlockedAt?: string | null;
  /** Soal yang belum punya kunci jawaban (FR-111). */
  missingKeyCount?: number;
  /** File sedang disiapkan: tombol memproses dan pilihan terkunci. */
  busy?: boolean;
  /** Pesan kegagalan ekspor terakhir. */
  error?: string | null;
  onExport: (format: ExportFormat, options: ExportOptions) => void;
  /** Pilihan awal; bawaan PDF, 1 kolom, kunci ikut. */
  initialFormat?: ExportFormat;
  initialColumns?: SheetColumns;
  initialWithKey?: boolean;
}

/**
 * Pilihan ekspor soal ke kertas (S21, FR-107 s.d. FR-113): format file, tata
 * letak, dan kunci jawaban. Hanya tampilan; pembuatan file ada di
 * `ExportQuestionsControl`.
 */
export function ExportQuestionsDialog({
  open,
  onOpenChange,
  pdfBlockedAt = null,
  missingKeyCount = 0,
  busy = false,
  error = null,
  onExport,
  initialFormat = "pdf",
  initialColumns = 1,
  initialWithKey = true,
}: ExportQuestionsDialogProps) {
  const id = useId();
  const [chosenFormat, setFormat] = useState<ExportFormat>(initialFormat);
  const [columns, setColumns] = useState<ColumnChoice>(initialColumns === 2 ? "2" : "1");
  const [withKey, setWithKey] = useState(initialWithKey);
  // PDF cannot draw some of the text: Word is the only choice left.
  const format: ExportFormat = pdfBlockedAt ? "docx" : chosenFormat;

  return (
    <Dialog open={open} onOpenChange={(next) => (busy ? undefined : onOpenChange(next))}>
      <DialogContent hideClose={busy}>
        <DialogHeader>
          <DialogTitle>{EXPORT_BUTTON_LABEL}</DialogTitle>
          <DialogDescription>Unduh naskah soal siap cetak ukuran A4.</DialogDescription>
        </DialogHeader>

        <form
          className="flex flex-col gap-4"
          onSubmit={(event) => {
            event.preventDefault();
            onExport(format, { columns: columns === "2" ? 2 : 1, withKey });
          }}
        >
          {pdfBlockedAt ? (
            <Banner variant="warning">
              PDF belum mendukung sebagian aksara di {pdfBlockedAt}. Pakai format Word (.docx).
            </Banner>
          ) : null}

          <div className="flex flex-col gap-1">
            <span className="text-sm font-medium text-text">Format file</span>
            <SegmentedControl<ExportFormat>
              label="Format file"
              options={[
                { value: "pdf", label: "PDF", disabled: Boolean(pdfBlockedAt) },
                { value: "docx", label: "Word (.docx)" },
              ]}
              value={format}
              onChange={setFormat}
              disabled={busy}
            />
            <p className="text-xs text-text-muted">{FORMAT_HINT[format]}</p>
          </div>

          <div className="flex flex-col gap-1">
            <span className="text-sm font-medium text-text">Tata letak</span>
            <SegmentedControl<ColumnChoice>
              label="Tata letak"
              options={[
                { value: "1", label: "1 kolom" },
                { value: "2", label: "2 kolom" },
              ]}
              value={columns}
              onChange={setColumns}
              disabled={busy}
            />
            {columns === "2" ? <p className="text-xs text-text-muted">{TWO_COLUMN_HINT}</p> : null}
          </div>

          <label
            htmlFor={`${id}-key`}
            className="flex min-h-12 cursor-pointer items-center justify-between gap-4"
          >
            <span className="flex flex-col gap-0.5">
              <span id={`${id}-key-title`} className="text-sm font-semibold text-text">
                Sertakan kunci jawaban
              </span>
              <span id={`${id}-key-desc`} className="text-xs text-text-muted">
                Kunci dicetak di halaman terakhir yang terpisah, khusus guru.
              </span>
            </span>
            <span className="relative inline-flex shrink-0 items-center">
              <input
                id={`${id}-key`}
                type="checkbox"
                role="switch"
                aria-labelledby={`${id}-key-title`}
                aria-describedby={`${id}-key-desc`}
                checked={withKey}
                disabled={busy}
                onChange={(event) => setWithKey(event.target.checked)}
                className="peer sr-only"
              />
              <span
                aria-hidden="true"
                className="h-6 w-11 rounded-full border border-neutral-500 bg-neutral-100 transition-colors peer-checked:border-primary-600 peer-checked:bg-primary-600 peer-focus-visible:ring-2 peer-focus-visible:ring-primary-500 peer-focus-visible:ring-offset-2 peer-disabled:opacity-50"
              />
              <span
                aria-hidden="true"
                className="absolute left-1 size-4 rounded-full bg-surface shadow-card transition-transform peer-checked:translate-x-5"
              />
            </span>
          </label>

          {withKey && missingKeyCount > 0 ? (
            <Banner variant="info">
              {missingKeyCount} soal belum punya kunci jawaban. Di lembar kunci ditulis tanda strip.
            </Banner>
          ) : null}
          {error ? <Banner variant="danger">{error}</Banner> : null}

          <DialogFooter>
            <Button
              type="button"
              variant="secondary"
              disabled={busy}
              onClick={() => onOpenChange(false)}
            >
              Batal
            </Button>
            <Button type="submit" loading={busy}>
              {busy ? null : <FileDown aria-hidden="true" />}
              {busy ? "Menyiapkan file…" : "Ekspor"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
