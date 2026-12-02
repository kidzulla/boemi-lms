import { Filter, Inbox, Plus } from "lucide-react";
import { useCallback, useId, useRef, useState } from "react";

import type { MonitorParticipant } from "@/api/client";
import { Button } from "@/components/ui/button";
import { useDismiss } from "@/lib/hooks/use-dismiss";
import {
  FILTER_COLUMN_LABEL,
  displayStatus,
  rowKey,
  type FilterColumn,
  type FilterOption,
} from "@/lib/monitor";
import { cn } from "@/lib/utils";
import {
  MonitorStatusBadge,
  MonitorTimeCell,
  MonitorViolationCell,
  TruncatedText,
} from "./monitor-cells";

export interface ColumnFilterProps {
  column: FilterColumn;
  options: FilterOption[];
  selected: string[];
  onChange: (values: string[]) => void;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

/**
 * Filter di header kolom (FR-62): popover dengan kolom cari, centang ganda,
 * dan jumlah siswa per pilihan; "Tampilkan semua" mengosongkan kolom ini.
 */
export function ColumnFilter({
  column,
  options,
  selected,
  onChange,
  open,
  onOpenChange,
}: ColumnFilterProps) {
  const label = FILTER_COLUMN_LABEL[column];
  const [query, setQuery] = useState("");
  const wrapRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const close = useCallback(() => onOpenChange(false), [onOpenChange]);
  useDismiss(open, wrapRef, close, triggerRef);
  const id = useId();
  const q = query.trim().toLocaleLowerCase("id");
  const shown = q ? options.filter((o) => o.label.toLocaleLowerCase("id").includes(q)) : options;
  const active = selected.length > 0;

  const toggle = (value: string) =>
    onChange(selected.includes(value) ? selected.filter((v) => v !== value) : [...selected, value]);

  return (
    <div ref={wrapRef} className="relative">
      <button
        ref={triggerRef}
        type="button"
        aria-expanded={open}
        aria-haspopup="dialog"
        aria-label={`Filter ${label}${active ? `, ${selected.length} dipilih` : ""}`}
        onClick={() => {
          setQuery("");
          onOpenChange(!open);
        }}
        className={cn(
          "-ml-2 inline-flex h-8 items-center gap-1.5 rounded-sm px-2 text-xs font-medium uppercase tracking-wide",
          open && "bg-neutral-100",
          active || open ? "text-text" : "text-text-muted",
        )}
      >
        {label}
        <Filter className="size-3.5" aria-hidden="true" />
        {active ? (
          <span className="flex size-5 items-center justify-center rounded-full bg-primary-600 text-xs font-semibold text-neutral-0">
            {selected.length}
          </span>
        ) : null}
      </button>
      {open ? (
        <div
          role="dialog"
          aria-label={`Filter ${label}`}
          className="absolute left-0 top-full z-10 mt-1 flex w-56 flex-col gap-2 rounded-lg border border-border bg-surface p-2 text-sm shadow-card"
        >
          <p className="px-1 text-sm font-semibold text-text">Filter {label}</p>
          <input
            type="search"
            aria-label={`Cari ${label.toLowerCase()}`}
            placeholder={`Cari ${label.toLowerCase()}`}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            className="h-10 rounded-md border border-border bg-surface px-3 text-base font-normal text-text placeholder:text-text-muted"
          />
          <ul className="flex max-h-60 flex-col overflow-y-auto" aria-label={`Pilihan ${label}`}>
            {shown.length === 0 ? (
              <li className="px-2 py-2 text-sm font-normal text-text-muted">Tidak ditemukan</li>
            ) : (
              shown.map((o) => {
                const inputId = `${id}-${o.value}`;
                return (
                  <li key={o.value}>
                    <label
                      htmlFor={inputId}
                      className="flex min-h-10 cursor-pointer items-center gap-2 rounded-md px-2 font-normal text-text hover:bg-surface-muted"
                    >
                      <input
                        id={inputId}
                        type="checkbox"
                        checked={selected.includes(o.value)}
                        onChange={() => toggle(o.value)}
                        className="size-4 accent-primary-600"
                      />
                      <span
                        className={cn("min-w-0 flex-1 truncate", column === "room" && "font-mono")}
                      >
                        {o.label}
                      </span>
                      <span className="tabular-nums text-text-muted">{o.count}</span>
                    </label>
                  </li>
                );
              })
            )}
          </ul>
          <div className="mt-1 flex justify-between border-t border-border pt-2">
            <Button type="button" variant="ghost" size="sm" onClick={() => onChange([])}>
              Tampilkan semua
            </Button>
            <Button type="button" size="sm" onClick={close}>
              Selesai
            </Button>
          </div>
        </div>
      ) : null}
    </div>
  );
}

export type MonitorEmptyKind = "no-rooms" | "no-match" | "loading";

export interface MonitorTableProps {
  /** Baris yang sudah difilter dan diurutkan. */
  rows: MonitorParticipant[];
  titles: Record<string, string>;
  serverNow: string;
  elapsedMs: number;
  filterOptions: Record<FilterColumn, FilterOption[]>;
  filters: Record<FilterColumn, string[]>;
  onFilterChange: (column: FilterColumn, values: string[]) => void;
  /** Isi saat `rows` kosong. */
  emptyKind?: MonitorEmptyKind;
  onAdd?: () => void;
  /** Popover yang terbuka sejak awal (story). */
  defaultOpenColumn?: FilterColumn;
}

const HEADERS: {
  key: string;
  label: string;
  filter?: FilterColumn;
  align?: "right";
  /** Lebar kolom tetap; kolom tanpa lebar mengisi sisanya. */
  width?: string;
}[] = [
  { key: "name", label: "Nama siswa" },
  { key: "class", label: "Kelas", filter: "class", width: "w-24" },
  { key: "room", label: "Room ID", filter: "room", width: "w-28" },
  { key: "exam", label: "Ujian", filter: "exam", width: "w-48" },
  { key: "status", label: "Status", filter: "status", width: "w-48" },
  { key: "time", label: "Waktu", width: "w-32" },
  { key: "violations", label: "Pelanggaran", align: "right", width: "w-48" },
];

/**
 * Tabel gabungan semua room yang diawasi (FR-56, FR-58, FR-62): Nama siswa,
 * Kelas, Room ID, Ujian, Status, Waktu, Pelanggaran. Baris Kesempatan
 * terakhir berlatar `danger-50`, Perlu ditegur `warning-50` (FR-74). Hanya-baca: tidak ada aksi terhadap siswa (FR-57).
 */
export function MonitorTable({
  rows,
  titles,
  serverNow,
  elapsedMs,
  filterOptions,
  filters,
  onFilterChange,
  emptyKind,
  onAdd,
  defaultOpenColumn,
}: MonitorTableProps) {
  const [openColumn, setOpenColumn] = useState<FilterColumn | null>(defaultOpenColumn ?? null);

  return (
    <div className="relative overflow-x-auto rounded-lg border border-border bg-surface">
      <table className="w-full min-w-5xl table-fixed border-collapse text-sm">
        <caption className="sr-only">Siswa yang diawasi</caption>
        <colgroup>
          {HEADERS.map((h) => (
            <col key={h.key} className={h.width} />
          ))}
        </colgroup>
        <thead className="bg-surface-muted">
          <tr>
            {HEADERS.map((h) => (
              <th
                key={h.key}
                scope="col"
                className={cn(
                  "h-10 whitespace-nowrap px-3 font-normal",
                  h.align === "right" ? "text-right" : "text-left",
                )}
              >
                {h.filter ? (
                  <ColumnFilter
                    column={h.filter}
                    options={filterOptions[h.filter]}
                    selected={filters[h.filter]}
                    onChange={(values) => onFilterChange(h.filter as FilterColumn, values)}
                    open={openColumn === h.filter}
                    onOpenChange={(open) => setOpenColumn(open ? (h.filter ?? null) : null)}
                  />
                ) : (
                  <span className="text-xs font-medium uppercase tracking-wide text-text-muted">
                    {h.label}
                  </span>
                )}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.length === 0 ? (
            <tr>
              <td colSpan={HEADERS.length} className="px-4 py-10">
                <EmptyBody kind={emptyKind ?? "no-match"} onAdd={onAdd} />
              </td>
            </tr>
          ) : (
            rows.map((p) => (
              <tr
                key={rowKey(p)}
                className={cn(
                  "border-t border-border",
                  displayStatus(p) === "last_chance"
                    ? "bg-danger-50"
                    : displayStatus(p) === "attention"
                      ? "bg-warning-50"
                      : "bg-surface",
                )}
              >
                <td className="h-12 break-words px-3 py-2 font-semibold text-text">
                  {p.full_name}
                </td>
                <td className="px-3 py-2 text-text">{p.class_name ?? "–"}</td>
                <td className="px-3 py-2 font-mono font-medium tracking-wide text-text">
                  {p.room_code}
                </td>
                <td className="px-3 py-2 text-text">
                  <TruncatedText text={titles[p.room_code] ?? p.room_code} lines={2} />
                </td>
                <td className="px-3 py-2">
                  <MonitorStatusBadge participant={p} />
                </td>
                <td className="px-3 py-2">
                  <MonitorTimeCell participant={p} serverNow={serverNow} elapsedMs={elapsedMs} />
                </td>
                <td className="px-3 py-2">
                  <MonitorViolationCell participant={p} />
                </td>
              </tr>
            ))
          )}
        </tbody>
      </table>
    </div>
  );
}

/**
 * Isi kosong tabel/daftar kartu (DESIGN_SYSTEM 7): "Belum ada room yang
 * diawasi", "Tidak ada siswa yang cocok", atau memuat.
 */
export function EmptyBody({ kind, onAdd }: { kind: MonitorEmptyKind; onAdd?: () => void }) {
  if (kind === "loading") {
    return (
      <p className="text-center text-sm text-text-muted" aria-live="polite">
        Memuat siswa…
      </p>
    );
  }
  if (kind === "no-rooms") {
    return (
      <div className="flex flex-col items-center gap-2 text-center">
        <Inbox className="size-8 text-text-muted" aria-hidden="true" />
        <p className="text-base font-medium text-text">Belum ada room yang diawasi</p>
        <p className="max-w-md text-sm text-text-muted">
          Klik Tambah room dan masukkan Room ID. Siswa dari room itu langsung muncul di sini.
        </p>
        {onAdd ? (
          <Button type="button" variant="secondary" className="mt-2" onClick={onAdd}>
            <Plus aria-hidden="true" />
            Tambah room
          </Button>
        ) : null}
      </div>
    );
  }
  return (
    <div className="flex flex-col items-center gap-1 text-center">
      <p className="text-base font-medium text-text">Tidak ada siswa yang cocok</p>
      <p className="text-sm text-text-muted">Ubah atau hapus filter untuk melihat siswa lain.</p>
    </div>
  );
}
