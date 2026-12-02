import { cn } from "@/lib/utils";

export interface QuestionNavigatorProps {
  total: number;
  /** Indeks soal aktif (0-based). */
  current: number;
  /** Indeks soal yang sudah dijawab. */
  answered: ReadonlySet<number>;
  onSelect: (index: number) => void;
  className?: string;
}

/** "12 dari 20 soal sudah dijawab" (judul lembar/panel Navigasi soal). */
// eslint-disable-next-line react-refresh/only-export-components
export function answeredSummary(answered: ReadonlySet<number>, total: number): string {
  const count = [...answered].filter((i) => i >= 0 && i < total).length;
  return `${count} dari ${total} soal sudah dijawab`;
}

/**
 * Grid nomor soal (docs/DESIGN_SYSTEM.md 5): dijawab (kotak terisi), belum
 * (kotak kosong), soal aktif (cincin + `aria-current`), plus legenda. Sel
 * 48 px (area sentuh halaman ujian). Di HP tampil di bottom sheet, di
 * desktop di panel kanan; judul "Navigasi soal" dipasang pemanggil, ringkasan
 * "x dari y soal sudah dijawab" tepat di bawahnya.
 */
export function QuestionNavigator({
  total,
  current,
  answered,
  onSelect,
  className,
}: QuestionNavigatorProps) {
  return (
    <nav aria-label="Navigasi soal" className={cn("flex flex-col gap-4", className)}>
      <p className="text-sm text-text-muted">{answeredSummary(answered, total)}</p>
      <ol className="grid grid-cols-6 gap-2 lg:grid-cols-5">
        {Array.from({ length: total }, (_, i) => {
          const done = answered.has(i);
          return (
            <li key={i}>
              <button
                type="button"
                aria-current={i === current ? "step" : undefined}
                aria-label={`Soal ${i + 1}${done ? ", sudah dijawab" : ", belum dijawab"}`}
                onClick={() => onSelect(i)}
                className={cn(
                  "flex h-12 w-full items-center justify-center rounded-sm border text-sm font-semibold tabular-nums transition-colors",
                  done
                    ? "border-primary-600 bg-primary-600 text-neutral-0"
                    : "border-neutral-500 bg-surface text-text hover:bg-surface-muted",
                  i === current && "ring-2 ring-text ring-offset-2 ring-offset-surface",
                )}
              >
                {i + 1}
              </button>
            </li>
          );
        })}
      </ol>
      <p className="flex flex-wrap gap-x-4 gap-y-2 text-sm text-text-muted">
        <span className="inline-flex items-center gap-1">
          <i aria-hidden="true" className="size-3.5 rounded-xs bg-primary-600" />
          Sudah dijawab
        </span>
        <span className="inline-flex items-center gap-1">
          <i aria-hidden="true" className="size-3.5 rounded-xs border border-neutral-500" />
          Belum dijawab
        </span>
        <span className="inline-flex items-center gap-1">
          <i
            aria-hidden="true"
            className="size-3.5 rounded-xs border border-neutral-500 ring-2 ring-text ring-offset-1 ring-offset-surface"
          />
          Sedang dibuka
        </span>
      </p>
    </nav>
  );
}
