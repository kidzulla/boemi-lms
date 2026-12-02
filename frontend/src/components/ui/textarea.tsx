import type { ComponentProps } from "react";

import { cn } from "@/lib/utils";

export interface TextareaFieldProps extends Omit<ComponentProps<"textarea">, "id"> {
  id: string;
  label: string;
  error?: string;
  hint?: string;
  /** Teks kecil di kanan bawah, mis. penghitung "12 / 280". */
  counter?: string;
}

/** Textarea dengan label, hint/error, dan penghitung opsional. */
export function TextareaField({
  id,
  label,
  error,
  hint,
  counter,
  className,
  ...props
}: TextareaFieldProps) {
  const describedBy = error ? `${id}-error` : hint ? `${id}-hint` : undefined;
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="text-sm font-medium text-text">
        {label}
      </label>
      <textarea
        id={id}
        aria-invalid={error ? true : undefined}
        aria-describedby={describedBy}
        className={cn(
          "min-h-24 rounded-md border bg-surface px-3 py-2 text-base text-text placeholder:text-text-muted disabled:cursor-not-allowed disabled:bg-surface-muted disabled:opacity-70",
          error ? "border-danger-600" : "border-border",
          className,
        )}
        {...props}
      />
      <div className="flex items-start justify-between gap-2">
        {error ? (
          <p id={`${id}-error`} role="alert" className="text-sm text-danger-600">
            {error}
          </p>
        ) : hint ? (
          <p id={`${id}-hint`} className="text-sm text-text-muted">
            {hint}
          </p>
        ) : (
          <span />
        )}
        {counter ? (
          <span className="shrink-0 text-xs tabular-nums text-text-muted" aria-live="polite">
            {counter}
          </span>
        ) : null}
      </div>
    </div>
  );
}
