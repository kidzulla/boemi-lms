import { Eye, EyeOff } from "lucide-react";
import { useState, type ComponentProps } from "react";

import { cn } from "@/lib/utils";

export interface PasswordFieldProps extends Omit<ComponentProps<"input">, "id" | "type"> {
  id: string;
  label: string;
  error?: string;
  hint?: string;
  /** Tampilkan password sejak awal (form akun yang diisi super admin, DESIGN_SYSTEM 5.1). */
  initiallyVisible?: boolean;
}

/**
 * Field password dengan ikon mata di dalam field (docs/DESIGN_SYSTEM.md 5.1):
 * tersembunyi + "Tampilkan password", terlihat + "Sembunyikan password".
 */
export function PasswordField({
  id,
  label,
  error,
  hint,
  className,
  disabled,
  initiallyVisible = false,
  ...props
}: PasswordFieldProps) {
  const [visible, setVisible] = useState(initiallyVisible);
  const describedBy = error ? `${id}-error` : hint ? `${id}-hint` : undefined;
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="text-sm font-medium text-text">
        {label}
      </label>
      <div className="relative">
        <input
          id={id}
          type={visible ? "text" : "password"}
          disabled={disabled}
          aria-invalid={error ? true : undefined}
          aria-describedby={describedBy}
          className={cn(
            "h-10 w-full rounded-md border bg-surface pl-3 pr-12 text-base text-text disabled:cursor-not-allowed disabled:bg-surface-muted disabled:opacity-70",
            error ? "border-danger-600" : "border-border",
            className,
          )}
          {...props}
        />
        <button
          type="button"
          onClick={() => setVisible((v) => !v)}
          disabled={disabled}
          aria-label={visible ? "Sembunyikan password" : "Tampilkan password"}
          aria-pressed={visible}
          className="absolute inset-y-0 right-0 flex w-10 items-center justify-center rounded-md text-text-muted hover:text-text disabled:pointer-events-none"
        >
          {visible ? (
            <EyeOff className="size-5" aria-hidden="true" />
          ) : (
            <Eye className="size-5" aria-hidden="true" />
          )}
        </button>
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
