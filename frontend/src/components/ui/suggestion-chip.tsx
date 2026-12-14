import { Lightbulb } from "lucide-react";

import { cn } from "@/lib/utils";

export interface SuggestionChipProps {
  /** Teks saran, ditampilkan apa adanya (teks biasa). */
  label: string;
  /** Tanpa `onPick` chip hanya menampilkan saran. */
  onPick?: (label: string) => void;
  /** Tombol nonaktif selama pilihan lain sedang diproses. */
  disabled?: boolean;
  className?: string;
}

/**
 * Saran topik dari cek relevansi (S19): chip bulat dengan ikon lampu. Dengan
 * `onPick` menjadi tombol "Pakai saran" yang mengisi field Bab atau subbab.
 * State: default, fokus, nonaktif, hanya-baca.
 */
export function SuggestionChip({ label, onPick, disabled, className }: SuggestionChipProps) {
  const base =
    "inline-flex min-h-10 max-w-full items-center gap-2 rounded-full border border-border bg-surface px-3 py-1 text-left text-sm text-text";
  const content = (
    <>
      <Lightbulb className="size-4 shrink-0 text-text-muted" aria-hidden="true" />
      <span className="min-w-0 whitespace-pre-wrap wrap-anywhere">{label}</span>
    </>
  );
  if (!onPick) return <span className={cn(base, className)}>{content}</span>;
  return (
    <button
      type="button"
      disabled={disabled}
      onClick={() => onPick(label)}
      aria-label={`Pakai saran: ${label}`}
      className={cn(
        base,
        "transition-colors hover:bg-surface-muted disabled:cursor-not-allowed disabled:opacity-60 disabled:hover:bg-surface",
        className,
      )}
    >
      {content}
    </button>
  );
}
