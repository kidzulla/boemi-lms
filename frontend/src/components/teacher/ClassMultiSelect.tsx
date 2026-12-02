import { ChevronDown } from "lucide-react";
import { useCallback, useId, useMemo, useRef, useState } from "react";

import type { RoomClass } from "@/api/client";
import { Button } from "@/components/ui/button";
import { useDismiss } from "@/lib/hooks/use-dismiss";
import { cn } from "@/lib/utils";

export interface ClassMultiSelectProps {
  id?: string;
  label: string;
  /** Kelas yang diampu untuk mapel terpilih. */
  classes: RoomClass[];
  value: string[];
  onChange: (ids: string[]) => void;
  hint?: string;
  error?: string;
  disabled?: boolean;
  /** Teks pemicu saat belum ada kelas yang bisa dipilih. */
  emptyText?: string;
  /** Mulai dalam keadaan terbuka (story). */
  defaultOpen?: boolean;
}

/** Filter kelas tanpa membedakan huruf besar/kecil. */
// eslint-disable-next-line react-refresh/only-export-components
export function filterClasses(classes: RoomClass[], query: string): RoomClass[] {
  const q = query.trim().toLowerCase();
  return q === "" ? classes : classes.filter((c) => c.name.toLowerCase().includes(q));
}

/**
 * Pilih banyak kelas sasaran (desain 03): pemicu berisi chip kelas terpilih,
 * popover dengan pencarian, daftar centang, Kosongkan dan Selesai.
 */
export function ClassMultiSelect({
  id: idProp,
  label,
  classes,
  value,
  onChange,
  hint,
  error,
  disabled = false,
  emptyText = "Pilih mata pelajaran dulu",
  defaultOpen = false,
}: ClassMultiSelectProps) {
  const autoId = useId();
  const id = idProp ?? autoId;
  const [open, setOpen] = useState(defaultOpen);
  const [query, setQuery] = useState("");
  const wrapRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const close = useCallback(() => setOpen(false), []);
  useDismiss(open, wrapRef, close, triggerRef);

  const selected = useMemo(() => classes.filter((c) => value.includes(c.id)), [classes, value]);
  const shown = filterClasses(classes, query);
  const noClasses = classes.length === 0;
  const describedBy = error ? `${id}-error` : hint ? `${id}-hint` : undefined;

  const toggle = (classId: string) =>
    onChange(value.includes(classId) ? value.filter((v) => v !== classId) : [...value, classId]);

  return (
    <div className="flex flex-col gap-1">
      <span id={`${id}-label`} className="text-sm font-medium text-text">
        {label}
      </span>
      <div ref={wrapRef} className="relative">
        <button
          ref={triggerRef}
          id={id}
          type="button"
          aria-labelledby={`${id}-label`}
          aria-describedby={describedBy}
          aria-haspopup="listbox"
          aria-expanded={open}
          aria-controls={`${id}-popover`}
          disabled={disabled || noClasses}
          onClick={() => setOpen((v) => !v)}
          className={cn(
            "flex min-h-10 w-full items-center gap-2 rounded-md border bg-surface px-3 py-1.5 text-left text-base text-text disabled:cursor-not-allowed disabled:bg-surface-muted disabled:opacity-70",
            error ? "border-danger-600" : open ? "border-primary-600" : "border-border",
          )}
        >
          <span className="flex min-w-0 flex-1 flex-wrap items-center gap-1.5">
            {noClasses ? (
              <span className="text-text-muted">{emptyText}</span>
            ) : selected.length === 0 ? (
              <span className="text-text-muted">Pilih kelas</span>
            ) : (
              selected.map((c) => (
                <span
                  key={c.id}
                  className="rounded-sm bg-neutral-100 px-2 py-0.5 text-sm font-medium text-text"
                >
                  {c.name}
                </span>
              ))
            )}
          </span>
          <ChevronDown className="size-4 shrink-0 text-text-muted" aria-hidden="true" />
        </button>
        {open ? (
          <div
            id={`${id}-popover`}
            className="absolute inset-x-0 top-full z-40 mt-1 flex flex-col gap-2 rounded-md border border-border bg-surface p-2 shadow-card"
          >
            <input
              type="search"
              aria-label="Cari kelas"
              placeholder="Cari kelas"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              className="h-10 w-full rounded-md border border-border bg-surface px-3 text-base text-text"
            />
            <div
              role="listbox"
              aria-multiselectable="true"
              aria-label={label}
              className="flex max-h-60 flex-col overflow-y-auto"
            >
              {shown.map((c) => {
                const checked = value.includes(c.id);
                return (
                  <label
                    key={c.id}
                    role="option"
                    aria-selected={checked}
                    className={cn(
                      "flex min-h-11 cursor-pointer items-center gap-3 rounded-sm px-2 text-base font-medium text-text",
                      checked ? "bg-primary-50" : "hover:bg-surface-muted",
                    )}
                  >
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() => toggle(c.id)}
                      className="size-4 accent-primary-600"
                    />
                    {c.name}
                    <span className="ml-auto text-xs font-normal text-text-muted">
                      {c.academic_year}
                    </span>
                  </label>
                );
              })}
              {shown.length === 0 ? (
                <p className="p-2 text-sm text-text-muted">Kelas tidak ditemukan</p>
              ) : null}
            </div>
            <div className="flex justify-between gap-2 border-t border-border pt-2">
              <Button type="button" variant="ghost" onClick={() => onChange([])}>
                Kosongkan
              </Button>
              <Button
                type="button"
                onClick={() => {
                  setOpen(false);
                  triggerRef.current?.focus();
                }}
              >
                Selesai
              </Button>
            </div>
          </div>
        ) : null}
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
