import { ChevronDown, ChevronUp } from "lucide-react";
import { useId, useState } from "react";

import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogHeader, DialogTitle } from "@/components/ui/lite-dialog";
import {
  FILTER_COLUMNS,
  FILTER_COLUMN_LABEL,
  type FilterColumn,
  type FilterOption,
  type MonitorFilters,
} from "@/lib/monitor";
import { cn } from "@/lib/utils";

const ALL_LABEL: Record<FilterColumn, string> = {
  class: "Semua kelas",
  room: "Semua room",
  exam: "Semua ujian",
  status: "Semua status",
};

interface DropdownProps {
  column: FilterColumn;
  options: FilterOption[];
  selected: string[];
  onChange: (values: string[]) => void;
  open: boolean;
  onToggle: () => void;
  titles: Record<string, string>;
}

function SheetDropdown({
  column,
  options,
  selected,
  onChange,
  open,
  onToggle,
  titles,
}: DropdownProps) {
  const id = useId();
  const label = FILTER_COLUMN_LABEL[column];
  const [query, setQuery] = useState("");
  const q = query.trim().toLocaleLowerCase("id");
  const shown = q
    ? options.filter(
        (o) =>
          o.label.toLocaleLowerCase("id").includes(q) ||
          (column === "room" && (titles[o.value] ?? "").toLocaleLowerCase("id").includes(q)),
      )
    : options;
  const chosen = options.filter((o) => selected.includes(o.value));
  const toggle = (value: string) =>
    onChange(selected.includes(value) ? selected.filter((v) => v !== value) : [...selected, value]);

  return (
    <div className="flex flex-col gap-1.5">
      <span id={`${id}-label`} className="text-sm font-medium text-text">
        {label}
      </span>
      <button
        type="button"
        aria-expanded={open}
        aria-controls={`${id}-panel`}
        aria-labelledby={`${id}-label`}
        onClick={() => {
          setQuery("");
          onToggle();
        }}
        className={cn(
          "flex min-h-10 items-center gap-2 rounded-md border bg-surface px-3 py-1.5 text-left",
          open ? "border-primary-600" : "border-border",
        )}
      >
        <span className="flex min-w-0 flex-1 flex-wrap gap-1">
          {chosen.length === 0 ? (
            <span className="text-sm text-text-muted">{ALL_LABEL[column]}</span>
          ) : (
            chosen.map((o) => (
              <span
                key={o.value}
                className={cn(
                  "rounded-sm bg-neutral-100 px-2 text-sm text-text",
                  column === "room" && "font-mono",
                )}
              >
                {o.label}
              </span>
            ))
          )}
        </span>
        {open ? (
          <ChevronUp className="size-4 shrink-0 text-text-muted" aria-hidden="true" />
        ) : (
          <ChevronDown className="size-4 shrink-0 text-text-muted" aria-hidden="true" />
        )}
      </button>
      {open ? (
        <div id={`${id}-panel`} className="flex flex-col gap-1 rounded-md border border-border p-2">
          <input
            type="search"
            aria-label={`Cari ${label.toLowerCase()}`}
            placeholder={`Cari ${label.toLowerCase()}`}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            className="h-10 rounded-md border border-border bg-surface px-3 text-base text-text placeholder:text-text-muted"
          />
          <ul
            role="listbox"
            aria-multiselectable="true"
            aria-label={label}
            className="flex max-h-60 flex-col overflow-y-auto"
          >
            {shown.length === 0 ? (
              <li className="px-2 py-2 text-sm text-text-muted">Tidak ditemukan</li>
            ) : (
              shown.map((o) => {
                const on = selected.includes(o.value);
                return (
                  <li
                    key={o.value}
                    role="option"
                    aria-selected={on}
                    tabIndex={0}
                    onClick={() => toggle(o.value)}
                    onKeyDown={(e) => {
                      if (e.key === " " || e.key === "Enter") {
                        e.preventDefault();
                        toggle(o.value);
                      }
                    }}
                    className={cn(
                      "flex min-h-11 cursor-pointer items-center gap-2 rounded-md px-2",
                      on ? "bg-primary-50" : "hover:bg-surface-muted",
                    )}
                  >
                    <input
                      type="checkbox"
                      tabIndex={-1}
                      aria-hidden="true"
                      checked={on}
                      readOnly
                      className="pointer-events-none size-4 accent-primary-600"
                    />
                    <span className="flex min-w-0 flex-1 flex-col">
                      <span
                        className={cn(
                          "truncate text-base font-medium text-text",
                          column === "room" && "font-mono",
                        )}
                      >
                        {o.label}
                      </span>
                      {column === "room" && titles[o.value] ? (
                        <span className="truncate text-xs text-text-muted">{titles[o.value]}</span>
                      ) : null}
                    </span>
                    <span className="shrink-0 text-xs text-text-muted">{o.count} siswa</span>
                  </li>
                );
              })
            )}
          </ul>
        </div>
      ) : null}
    </div>
  );
}

export interface MonitorFilterSheetProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  options: Record<FilterColumn, FilterOption[]>;
  filters: MonitorFilters;
  onFilterChange: (column: FilterColumn, values: string[]) => void;
  onClear: () => void;
  /** Jumlah siswa yang tampil dengan filter sekarang. */
  shownCount: number;
  titles: Record<string, string>;
  /** Dropdown yang terbuka sejak awal (story). */
  defaultOpenColumn?: FilterColumn;
}

/**
 * Filter di HP (FR-62): bottom sheet "Filter siswa" berisi empat dropdown
 * (Kelas, Room ID, Ujian, Status) pola `ClassMultiSelect`. Filter berlaku
 * langsung; "Tampilkan {n} siswa" hanya menutup sheet.
 */
export function MonitorFilterSheet({
  open,
  onOpenChange,
  options,
  filters,
  onFilterChange,
  onClear,
  shownCount,
  titles,
  defaultOpenColumn,
}: MonitorFilterSheetProps) {
  const [openColumn, setOpenColumn] = useState<FilterColumn | null>(defaultOpenColumn ?? null);
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent size="md" placement="bottom">
        <DialogHeader>
          <DialogTitle>Filter siswa</DialogTitle>
        </DialogHeader>
        <div className="flex flex-col gap-4">
          {FILTER_COLUMNS.map((column) => (
            <SheetDropdown
              key={column}
              column={column}
              options={options[column]}
              selected={filters[column]}
              onChange={(values) => onFilterChange(column, values)}
              open={openColumn === column}
              onToggle={() => setOpenColumn((c) => (c === column ? null : column))}
              titles={titles}
            />
          ))}
        </div>
        <div className="flex gap-2 border-t border-border pt-4">
          <Button type="button" variant="secondary" className="h-12 flex-1" onClick={onClear}>
            Hapus filter
          </Button>
          <Button type="button" className="h-12 flex-1" onClick={() => onOpenChange(false)}>
            Tampilkan {shownCount} siswa
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
