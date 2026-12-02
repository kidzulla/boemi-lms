import { cn } from "@/lib/utils";

export interface FilterChipOption<V extends string = string> {
  value: V;
  label: string;
  count?: number;
}

export interface FilterChipsProps<V extends string = string> {
  options: FilterChipOption<V>[];
  value: V;
  onChange: (value: V) => void;
  /** `aria-label` grup, mis. "Filter status kelas". */
  label: string;
  className?: string;
  /** `pill`: chip bulat, terpilih berwarna tinta (desain beranda siswa). */
  variant?: "default" | "pill";
}

/** Deretan tombol filter dengan `aria-pressed`; jumlah ditampilkan "Aktif · 12". */
export function FilterChips<V extends string = string>({
  options,
  value,
  onChange,
  label,
  className,
  variant = "default",
}: FilterChipsProps<V>) {
  const pill = variant === "pill";
  return (
    <div role="group" aria-label={label} className={cn("flex flex-wrap gap-2", className)}>
      {options.map((opt) => {
        const pressed = opt.value === value;
        return (
          <button
            key={opt.value}
            type="button"
            aria-pressed={pressed}
            onClick={() => onChange(opt.value)}
            className={cn(
              "inline-flex h-10 items-center gap-1 rounded-md border px-3 text-sm font-medium transition-colors",
              pressed
                ? "border-primary-600 bg-primary-50 text-primary-700"
                : "border-border bg-surface text-text hover:bg-surface-muted",
              pill && "shrink-0 rounded-full font-semibold",
              pill && (pressed ? "border-text bg-text text-neutral-0" : "border-neutral-500"),
            )}
          >
            {opt.label}
            {opt.count !== undefined ? (
              <span
                className={cn("tabular-nums", pressed ? "text-primary-700" : "text-text-muted")}
              >
                {" · "}
                {opt.count}
              </span>
            ) : null}
          </button>
        );
      })}
    </div>
  );
}
