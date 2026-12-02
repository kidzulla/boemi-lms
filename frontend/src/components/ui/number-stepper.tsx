import { Minus, Plus } from "lucide-react";

import { cn } from "@/lib/utils";

export interface NumberStepperProps {
  id: string;
  /** Nama kontrol untuk pembaca layar, mis. "Batas pelanggaran fokus". */
  label: string;
  value: number;
  onChange: (value: number) => void;
  min: number;
  max: number;
  disabled?: boolean;
  /** Id elemen keterangan/pesan error yang menjelaskan nilai. */
  describedBy?: string;
  invalid?: boolean;
  className?: string;
}

/**
 * Pemilih angka dengan tombol − dan + untuk rentang pendek (batas
 * pelanggaran fokus 2–10, ADR-19). Dipakai sebagai ganti slider: nilainya
 * selalu terbaca dan tepat di layar sentuh. State: default, di batas
 * bawah/atas (tombolnya nonaktif), error, disabled.
 */
export function NumberStepper({
  id,
  label,
  value,
  onChange,
  min,
  max,
  disabled = false,
  describedBy,
  invalid = false,
  className,
}: NumberStepperProps) {
  const atMin = value <= min;
  const atMax = value >= max;
  const button =
    "flex size-10 shrink-0 items-center justify-center text-text transition-colors hover:bg-surface-muted disabled:cursor-not-allowed disabled:opacity-50 [&_svg]:size-4";
  return (
    <div
      role="group"
      aria-label={label}
      aria-describedby={describedBy}
      className={cn(
        "inline-flex h-10 shrink-0 items-stretch overflow-hidden rounded-md border bg-surface",
        invalid ? "border-danger-600" : "border-border",
        disabled && "bg-surface-muted opacity-70",
        className,
      )}
    >
      <button
        type="button"
        aria-label="Kurangi"
        disabled={disabled || atMin}
        onClick={() => onChange(Math.max(min, value - 1))}
        className={button}
      >
        <Minus aria-hidden="true" />
      </button>
      <output
        id={id}
        aria-live="polite"
        className="flex w-12 items-center justify-center border-x border-border text-base font-semibold tabular-nums text-text"
      >
        {value}
      </output>
      <button
        type="button"
        aria-label="Tambah"
        disabled={disabled || atMax}
        onClick={() => onChange(Math.min(max, value + 1))}
        className={button}
      >
        <Plus aria-hidden="true" />
      </button>
    </div>
  );
}
