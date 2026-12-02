import { Check, RefreshCw, TriangleAlert } from "lucide-react";

import { cn } from "@/lib/utils";

export type SaveIndicatorStatus = "idle" | "saving" | "saved" | "failed";

export interface SaveIndicatorProps {
  status: SaveIndicatorStatus;
  /** Dipanggil tombol "coba lagi" saat gagal. */
  onRetry?: () => void;
  className?: string;
}

/**
 * Status autosave (docs/DESIGN_SYSTEM.md 5 & 7): Menyimpan… / Tersimpan /
 * Gagal menyimpan, coba lagi. `aria-live="polite"`; selalu ikon + teks.
 */
export function SaveIndicator({ status, onRetry, className }: SaveIndicatorProps) {
  return (
    <div
      role="status"
      aria-live="polite"
      data-state={status}
      className={cn(
        "inline-flex min-h-6 items-center gap-1 text-sm font-medium",
        status === "saving" && "text-warning-600",
        status === "saved" && "text-primary-700",
        status === "failed" && "text-danger-600",
        className,
      )}
    >
      {status === "saving" ? (
        <>
          <RefreshCw className="size-4" aria-hidden="true" />
          <span>Menyimpan…</span>
        </>
      ) : status === "saved" ? (
        <>
          <Check className="size-4" aria-hidden="true" />
          <span>Tersimpan</span>
        </>
      ) : status === "failed" ? (
        <>
          <TriangleAlert className="size-4" aria-hidden="true" />
          <span>Gagal menyimpan,</span>
          <button
            type="button"
            onClick={onRetry}
            className="rounded-sm underline underline-offset-2"
          >
            coba lagi
          </button>
        </>
      ) : null}
    </div>
  );
}
