import { TriangleAlert } from "lucide-react";

import { cn } from "@/lib/utils";

export const OFFLINE_MESSAGE = "Koneksi terputus. Jawaban akan dikirim otomatis saat tersambung.";

export interface ConnectionBannerProps {
  /** Tampil hanya saat offline atau autosave gagal. */
  visible: boolean;
  /** Tombol "coba lagi" untuk memaksa kirim ulang sekarang. */
  onRetry?: () => void;
  className?: string;
}

/**
 * Banner danger selebar layar di bawah header halaman ujian
 * (docs/DESIGN_SYSTEM.md 6): offline / gagal simpan. Jawaban tetap antre di
 * klien (PRD 8.2).
 */
export function ConnectionBanner({ visible, onRetry, className }: ConnectionBannerProps) {
  if (!visible) return null;
  return (
    <div
      role="alert"
      className={cn(
        "flex items-start gap-3 border-b border-danger-600 bg-danger-50 px-4 py-3 text-danger-600 lg:px-8",
        className,
      )}
    >
      <TriangleAlert className="mt-0.5 size-5 shrink-0" aria-hidden="true" />
      <p className="min-w-0 flex-1 text-text">{OFFLINE_MESSAGE}</p>
      {onRetry ? (
        <button
          type="button"
          onClick={onRetry}
          className="shrink-0 rounded-sm font-medium underline underline-offset-2"
        >
          Coba lagi
        </button>
      ) : null}
    </div>
  );
}
