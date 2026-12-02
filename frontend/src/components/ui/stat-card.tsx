import type { ReactNode } from "react";

export interface StatCardProps {
  label: string;
  value: ReactNode;
  caption?: ReactNode;
  loading?: boolean;
}

/** Kartu angka dashboard (docs/DESIGN_SYSTEM.md 5): angka, label, memuat. */
export function StatCard({ label, value, caption, loading = false }: StatCardProps) {
  return (
    <section
      aria-busy={loading || undefined}
      className="flex flex-col gap-1 rounded-lg bg-surface p-4 shadow-card"
    >
      <p className="text-sm text-text-muted">{label}</p>
      {loading ? (
        <>
          <span className="sr-only">Memuat…</span>
          <div aria-hidden="true" className="h-8 w-16 animate-pulse rounded-sm bg-neutral-100" />
          <div aria-hidden="true" className="h-4 w-24 animate-pulse rounded-sm bg-neutral-100" />
        </>
      ) : (
        <>
          <p className="text-2xl font-semibold tabular-nums text-text">{value}</p>
          {caption ? <p className="text-sm text-text-muted">{caption}</p> : null}
        </>
      )}
    </section>
  );
}
