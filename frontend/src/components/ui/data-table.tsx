import { ArrowDown, ArrowUp, ArrowUpDown } from "lucide-react";
import type { ReactNode } from "react";

import { cn } from "@/lib/utils";
import { EmptyState } from "./empty-state";

export interface DataTableColumn<T> {
  key: string;
  header: ReactNode;
  align?: "left" | "right";
  sortable?: boolean;
  render: (row: T) => ReactNode;
  className?: string;
  /**
   * Kelas lebar kolom dari skala spacing, mis. `w-32`. Kolom tanpa `width`
   * membagi rata sisa lebar. Lebar tidak pernah mengikuti isi sel.
   */
  width?: string;
}

export interface SortState {
  key: string;
  direction: "asc" | "desc";
}

export interface DataTableProps<T> {
  columns: DataTableColumn<T>[];
  rows: T[];
  rowKey: (row: T) => string;
  loading?: boolean;
  empty?: ReactNode;
  highlightedRowKey?: string | null;
  sort?: SortState;
  onSortChange?: (sort: SortState) => void;
  /** Kolom aksi terakhir; `openUpward` true untuk dua baris terbawah. */
  actions?: (row: T, index: number, openUpward: boolean) => ReactNode;
  /** Kelas tambahan baris, mis. meredupkan baris arsip. */
  rowClassName?: (row: T) => string | undefined;
  /** Label tabel untuk pembaca layar. */
  caption?: string;
  /** Lebar minimum tabel sebelum digeser mendatar, mis. `min-w-5xl`. */
  minWidth?: string;
  /** Kelas lebar kolom aksi; default muat satu tombol ikon. */
  actionsWidth?: string;
}

const SKELETON_ROWS = 5;

/**
 * Tabel data admin (docs/DESIGN_SYSTEM.md 5): urut kolom, memuat, kosong,
 * baris disorot, satu kolom aksi. Dibungkus `overflow-x-auto` supaya bisa digeser di HP.
 *
 * Tata letak `table-fixed`: lebar kolom ditentukan `width` tiap kolom lewat
 * `<colgroup>`, bukan oleh isi baris yang sedang tampil, sehingga tabel tidak
 * bergeser saat difilter, diurutkan, berganti halaman, atau memuat.
 *
 * Pembungkusnya `relative`: teks `sr-only` di dalam tabel (caption, judul
 * kolom Aksi) berposisi absolut, dan tanpa leluhur berposisi ia lolos dari
 * `overflow-x-auto` lalu melebarkan seluruh halaman di HP, sehingga dialog
 * `fixed` tergeser keluar layar.
 */
export function DataTable<T>({
  columns,
  rows,
  rowKey,
  loading = false,
  empty,
  highlightedRowKey,
  sort,
  onSortChange,
  actions,
  rowClassName,
  caption,
  minWidth = "min-w-4xl",
  actionsWidth = "w-16",
}: DataTableProps<T>) {
  const colCount = columns.length + (actions ? 1 : 0);

  const toggleSort = (key: string) => {
    if (!onSortChange) return;
    if (sort?.key === key) {
      onSortChange({ key, direction: sort.direction === "asc" ? "desc" : "asc" });
    } else {
      onSortChange({ key, direction: "asc" });
    }
  };

  return (
    <div className="relative overflow-x-auto rounded-lg border border-border bg-surface">
      <table className={cn("w-full table-fixed border-collapse text-sm", minWidth)}>
        {caption ? <caption className="sr-only">{caption}</caption> : null}
        <colgroup>
          {columns.map((col) => (
            <col key={col.key} className={col.width} />
          ))}
          {actions ? <col className={actionsWidth} /> : null}
        </colgroup>
        <thead className="bg-surface-muted text-left text-xs uppercase tracking-wide text-text-muted">
          <tr>
            {columns.map((col) => {
              const active = sort?.key === col.key;
              const ariaSort = col.sortable
                ? active
                  ? sort.direction === "asc"
                    ? "ascending"
                    : "descending"
                  : "none"
                : undefined;
              const SortIcon = active
                ? sort.direction === "asc"
                  ? ArrowUp
                  : ArrowDown
                : ArrowUpDown;
              return (
                <th
                  key={col.key}
                  scope="col"
                  aria-sort={ariaSort}
                  className={cn(
                    "h-10 px-3 py-1 align-middle font-medium",
                    col.align === "right" && "text-right",
                    col.className,
                  )}
                >
                  {col.sortable ? (
                    <button
                      type="button"
                      onClick={() => toggleSort(col.key)}
                      className={cn(
                        "inline-flex h-8 items-center gap-1 rounded-sm text-left uppercase hover:text-text",
                        active && "text-text",
                      )}
                    >
                      {col.header}
                      <SortIcon className="size-3.5 shrink-0" aria-hidden="true" />
                    </button>
                  ) : (
                    col.header
                  )}
                </th>
              );
            })}
            {actions ? (
              <th scope="col" className="h-10 px-2">
                <span className="sr-only">Aksi</span>
              </th>
            ) : null}
          </tr>
        </thead>
        <tbody aria-busy={loading || undefined}>
          {loading ? (
            Array.from({ length: SKELETON_ROWS }).map((_, i) => (
              <tr key={i} className="border-t border-border">
                {columns.map((col) => (
                  <td key={col.key} className="h-12 px-3">
                    <div
                      aria-hidden="true"
                      className="h-4 w-full max-w-32 animate-pulse rounded-sm bg-neutral-100"
                    />
                  </td>
                ))}
                {actions ? <td className="px-2" /> : null}
              </tr>
            ))
          ) : rows.length === 0 ? (
            <tr>
              <td colSpan={colCount}>{empty ?? <EmptyState title="Belum ada data" />}</td>
            </tr>
          ) : (
            rows.map((row, index) => {
              const key = rowKey(row);
              const highlighted = highlightedRowKey === key;
              const openUpward = rows.length > 3 && index >= rows.length - 2;
              return (
                <tr
                  key={key}
                  data-highlighted={highlighted || undefined}
                  className={cn(
                    "border-t border-border transition-colors",
                    highlighted ? "bg-primary-50" : "hover:bg-surface-muted/60",
                    rowClassName?.(row),
                  )}
                >
                  {columns.map((col) => (
                    <td
                      key={col.key}
                      className={cn(
                        "h-12 break-words px-3 py-1 align-middle text-text",
                        col.align === "right" && "text-right tabular-nums",
                        col.className,
                      )}
                    >
                      {col.render(row)}
                    </td>
                  ))}
                  {actions ? (
                    <td className="px-2 text-right align-middle">
                      {actions(row, index, openUpward)}
                    </td>
                  ) : null}
                </tr>
              );
            })
          )}
          {loading ? (
            <tr>
              <td colSpan={colCount} className="sr-only">
                Memuat…
              </td>
            </tr>
          ) : null}
        </tbody>
      </table>
    </div>
  );
}
