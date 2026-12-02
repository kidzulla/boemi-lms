import { CircleAlert, Loader2 } from "lucide-react";
import type { ReactNode } from "react";

import { cn } from "@/lib/utils";

export type ExamOptionState = "idle" | "selected" | "saving" | "failed";

export interface ExamOptionCardProps {
  /** Huruf A–E hanya tampilan; id opsi asli tidak ditampilkan (docs/DESIGN_SYSTEM.md 6). */
  letter: string;
  /** Teks opsi; kosong bila opsi hanya gambar. */
  body?: string | null;
  imageUrl?: string | null;
  state: ExamOptionState;
  disabled?: boolean;
  onSelect: () => void;
  /** Isi tambahan (mis. tombol coba lagi) di bawah teks saat gagal simpan. */
  children?: ReactNode;
}

/**
 * Satu opsi jawaban di layar ujian (docs/DESIGN_SYSTEM.md 5): belum dipilih,
 * dipilih, menyimpan, gagal simpan. Area sentuh minimal 48 px. Pilihan tidak
 * hanya ditandai warna: bingkai menebal dan lingkaran huruf terisi; menyimpan
 * dan gagal simpan juga diberi ikon + teks.
 */
export function ExamOptionCard({
  letter,
  body,
  imageUrl,
  state,
  disabled = false,
  onSelect,
  children,
}: ExamOptionCardProps) {
  const chosen = state !== "idle";
  return (
    <button
      type="button"
      role="radio"
      aria-checked={chosen}
      disabled={disabled}
      onClick={onSelect}
      data-state={state}
      className={cn(
        "flex min-h-12 w-full items-start gap-3 rounded-md border px-4 py-3 text-left text-base text-text transition-colors disabled:cursor-not-allowed disabled:opacity-60",
        state === "idle" && "border-neutral-500 bg-surface hover:border-text",
        (state === "selected" || state === "saving") &&
          "border-primary-600 bg-primary-50 ring-1 ring-inset ring-primary-600",
        state === "failed" && "border-danger-600 bg-danger-50 ring-1 ring-inset ring-danger-600",
      )}
    >
      <span
        aria-hidden="true"
        className={cn(
          "flex size-7 shrink-0 items-center justify-center rounded-full border-2 text-sm font-bold",
          chosen
            ? "border-primary-600 bg-primary-600 text-neutral-0"
            : "border-neutral-500 text-text-muted",
          state === "failed" && "border-danger-600 bg-danger-600",
        )}
      >
        {letter}
      </span>
      <span className="flex min-w-0 flex-1 flex-col gap-2 pt-0.5">
        {body ? <span className="whitespace-pre-wrap">{body}</span> : null}
        {imageUrl ? (
          <img
            src={imageUrl}
            alt={body ? "" : `Gambar opsi ${letter}`}
            className="max-h-48 w-auto max-w-full rounded-sm bg-surface-muted object-contain"
          />
        ) : null}
        {children}
      </span>
      {state === "saving" || state === "failed" ? (
        <span
          className={cn(
            "flex shrink-0 items-center gap-1 pt-0.5 text-xs font-medium",
            state === "saving" ? "text-primary-700" : "text-danger-600",
          )}
        >
          {state === "saving" ? (
            <Loader2 className="size-4 animate-spin" aria-hidden="true" />
          ) : (
            <CircleAlert className="size-4" aria-hidden="true" />
          )}
          {state === "saving" ? "Menyimpan…" : "Gagal simpan"}
        </span>
      ) : null}
    </button>
  );
}
