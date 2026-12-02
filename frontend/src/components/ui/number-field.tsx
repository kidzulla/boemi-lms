import type { ComponentProps } from "react";

import { cn } from "@/lib/utils";

export interface NumberFieldProps extends Omit<
  ComponentProps<"input">,
  "id" | "type" | "value" | "onChange"
> {
  id: string;
  label: string;
  /** `null` saat kosong. */
  value: number | null;
  onChange: (value: number | null) => void;
  error?: string;
  hint?: string;
  /** Satuan di kanan field, mis. "menit". */
  unit?: string;
}

/** Input angka dengan satuan opsional (durasi room, ADR-07): default, error, disabled. */
export function NumberField({
  id,
  label,
  value,
  onChange,
  error,
  hint,
  unit,
  className,
  disabled,
  ...props
}: NumberFieldProps) {
  const describedBy = error ? `${id}-error` : hint ? `${id}-hint` : undefined;
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="text-sm font-medium text-text">
        {label}
      </label>
      <div className="flex items-center gap-2">
        <input
          id={id}
          type="number"
          inputMode="numeric"
          value={value ?? ""}
          disabled={disabled}
          aria-invalid={error ? true : undefined}
          aria-describedby={describedBy}
          onChange={(e) => {
            const raw = e.target.value;
            onChange(raw === "" ? null : Number(raw));
          }}
          className={cn(
            "h-10 w-32 rounded-md border bg-surface px-3 text-base text-text tabular-nums disabled:cursor-not-allowed disabled:bg-surface-muted disabled:opacity-70",
            error ? "border-danger-600" : "border-border",
            className,
          )}
          {...props}
        />
        {unit ? <span className="text-sm text-text-muted">{unit}</span> : null}
      </div>
      {error ? (
        <p id={`${id}-error`} role="alert" className="text-sm text-danger-600">
          {error}
        </p>
      ) : hint ? (
        <p id={`${id}-hint`} className="text-sm text-text-muted">
          {hint}
        </p>
      ) : null}
    </div>
  );
}
