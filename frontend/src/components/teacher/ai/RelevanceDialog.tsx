import { Banner } from "@/components/ui/banner";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { SuggestionChip } from "@/components/ui/suggestion-chip";

export interface RelevanceDialogProps {
  open: boolean;
  subject: string;
  grade: number;
  /** Alasan dari AI; ditampilkan sebagai teks biasa. */
  reason: string;
  topic: string;
  suggestions: string[];
  /** Tombol yang sedang diproses; semua pilihan nonaktif selama itu. */
  processing?: "continue" | "edit" | null;
  onContinue: () => void;
  /** Juga dipanggil saat Escape: peringatan ini wajib dijawab. */
  onEditTopic: () => void;
  /** Saran dipilih: seperti Ubah topik, tetapi form dibuka dengan saran itu. */
  onPickSuggestion: (suggestion: string) => void;
}

/**
 * Peringatan "Sebagian relevan" (frame 4): tanpa tombol X, dua pilihan sama
 * lebar. Tetap buat soal melanjutkan permintaan; Ubah topik membatalkannya
 * dan membuka form lagi dengan isian lama; memilih saran membatalkannya dan
 * membuka form dengan Bab atau subbab berisi saran itu. Jatah belum berkurang.
 */
export function RelevanceDialog({
  open,
  subject,
  grade,
  reason,
  topic,
  suggestions,
  processing = null,
  onContinue,
  onEditTopic,
  onPickSuggestion,
}: RelevanceDialogProps) {
  const busy = processing !== null;
  return (
    <Dialog open={open} onOpenChange={(next) => (!next && !busy ? onEditTopic() : undefined)}>
      <DialogContent
        size="md"
        hideClose
        role="alertdialog"
        className="max-md:bottom-0 max-md:top-auto max-md:w-full max-md:max-w-none max-md:translate-y-0 max-md:rounded-b-none max-md:px-4 max-md:pb-4"
      >
        <DialogHeader className="pr-0">
          <DialogTitle>Periksa topik dulu</DialogTitle>
          <DialogDescription className="sr-only">
            Topik hanya sebagian sesuai. Pilih Tetap buat soal atau Ubah topik.
          </DialogDescription>
        </DialogHeader>
        <Banner variant="warning">
          <p className="whitespace-pre-wrap wrap-anywhere">
            Topik ini hanya sebagian sesuai dengan {subject} kelas {grade}. {reason}
          </p>
        </Banner>
        <div className="flex flex-col gap-1">
          <span className="text-sm font-medium text-text">Topik yang kamu tulis</span>
          <p className="whitespace-pre-wrap rounded-md bg-surface-muted p-3 text-sm text-text wrap-anywhere">
            {topic}
          </p>
        </div>
        {suggestions.length > 0 ? (
          <div className="flex flex-col gap-2">
            <span className="text-sm font-medium text-text">Saran topik</span>
            <div className="flex flex-wrap gap-2">
              {suggestions.map((suggestion) => (
                <SuggestionChip
                  key={suggestion}
                  label={suggestion}
                  disabled={busy}
                  onPick={onPickSuggestion}
                />
              ))}
            </div>
          </div>
        ) : null}
        <p className="text-sm text-text-muted">
          Jatah hari ini belum berkurang. Jatah baru berkurang bila soal berhasil dibuat.
        </p>
        <div className="grid grid-cols-2 gap-2">
          <Button
            type="button"
            variant="secondary"
            disabled={busy}
            loading={processing === "edit"}
            onClick={onEditTopic}
          >
            Ubah topik
          </Button>
          <Button
            type="button"
            disabled={busy}
            loading={processing === "continue"}
            onClick={onContinue}
          >
            Tetap buat soal
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
