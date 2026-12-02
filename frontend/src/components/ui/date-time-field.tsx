import { cn } from "@/lib/utils";

export interface DateTimeFieldProps {
  id: string;
  label: string;
  /** ISO 8601 (UTC) atau `null` bila kosong. */
  value: string | null;
  onChange: (iso: string | null) => void;
  error?: string;
  hint?: string;
  disabled?: boolean;
  /** Batas bawah dalam ISO (opsional). */
  min?: string | null;
}

const pad = (n: number) => String(n).padStart(2, "0");

/** ISO → nilai `datetime-local` dalam zona waktu perangkat ("2026-11-20T07:00"). */
// eslint-disable-next-line react-refresh/only-export-components
export function isoToLocal(iso: string | null | undefined): string {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/** Nilai `datetime-local` → ISO UTC; kosong → `null`. */
// eslint-disable-next-line react-refresh/only-export-components
export function localToIso(local: string): string | null {
  if (local === "") return null;
  const d = new Date(local);
  return Number.isNaN(d.getTime()) ? null : d.toISOString();
}

/** Input tanggal-jam (penanda jadwal room, FR-02): default, error, disabled. */
export function DateTimeField({
  id,
  label,
  value,
  onChange,
  error,
  hint,
  disabled,
  min,
}: DateTimeFieldProps) {
  const describedBy = error ? `${id}-error` : hint ? `${id}-hint` : undefined;
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="text-sm font-medium text-text">
        {label}
      </label>
      <input
        id={id}
        type="datetime-local"
        value={isoToLocal(value)}
        min={min ? isoToLocal(min) : undefined}
        disabled={disabled}
        aria-invalid={error ? true : undefined}
        aria-describedby={describedBy}
        onChange={(e) => onChange(localToIso(e.target.value))}
        className={cn(
          "h-10 rounded-md border bg-surface px-3 text-base text-text disabled:cursor-not-allowed disabled:bg-surface-muted disabled:opacity-70",
          error ? "border-danger-600" : "border-border",
        )}
      />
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
