import { CalendarDays, ChevronDown, ChevronLeft, ChevronRight } from "lucide-react";
import { useCallback, useId, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { useDismiss } from "@/lib/hooks/use-dismiss";
import {
  dayKey,
  dayLabel,
  dayLongLabel,
  draftFromValue,
  monthGrid,
  monthLabel,
  parseDayKey,
  pickDay,
  scheduleError,
  scheduleSummary,
  scheduleValue,
  timeOptions,
  type ScheduleDraft,
} from "@/lib/teacher";
import { cn } from "@/lib/utils";

export interface ScheduleValue {
  start_label_at: string | null;
  end_label_at: string | null;
}

export interface DateRangePickerProps {
  id?: string;
  label: string;
  start: string | null | undefined;
  end: string | null | undefined;
  onChange: (value: ScheduleValue) => void;
  error?: string;
  disabled?: boolean;
  /** Mulai terbuka (story). */
  defaultOpen?: boolean;
  /** "Hari ini" untuk menonaktifkan tanggal lampau; default tanggal perangkat. */
  today?: Date;
}

const WEEKDAYS = ["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"];

const selectClass =
  "h-10 w-full rounded-md border border-border bg-surface px-3 font-mono text-base text-text";

/**
 * Jadwal mulai – tutup (desain 03): tombol ringkasan membuka kalender rentang
 * (klik tanggal mulai lalu tutup) dan pilihan jam per 30 menit. Hanya
 * penanda (FR-02); validasi "Jam tutup harus setelah jam mulai."
 */
export function DateRangePicker({
  id: idProp,
  label,
  start,
  end,
  onChange,
  error,
  disabled = false,
  defaultOpen = false,
  today = new Date(),
}: DateRangePickerProps) {
  const autoId = useId();
  const id = idProp ?? autoId;
  const committed = draftFromValue(start, end);
  const [open, setOpen] = useState(defaultOpen);
  const [draft, setDraft] = useState<ScheduleDraft>(committed);
  const initialMonth = committed.start ? parseDayKey(committed.start) : today;
  const [view, setView] = useState({
    year: initialMonth.getFullYear(),
    month: initialMonth.getMonth(),
  });
  const wrapRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const close = useCallback(() => setOpen(false), []);
  useDismiss(open, wrapRef, close, triggerRef);

  const todayKey = dayKey(today);
  const rangeError = scheduleError(draft);
  const times = timeOptions([draft.startTime, draft.endTime]);
  const endDay = draft.end ?? draft.start;

  const openPicker = () => {
    setDraft(committed);
    setOpen((v) => !v);
  };
  const shiftMonth = (delta: number) =>
    setView((v) => {
      const d = new Date(v.year, v.month + delta, 1);
      return { year: d.getFullYear(), month: d.getMonth() };
    });
  const apply = () => {
    if (!draft.start || rangeError) return;
    onChange(scheduleValue(draft));
    setOpen(false);
    triggerRef.current?.focus();
  };

  return (
    <div ref={wrapRef} className="flex flex-col gap-1">
      <span id={`${id}-label`} className="text-sm font-medium text-text">
        {label}
      </span>
      <button
        ref={triggerRef}
        id={id}
        type="button"
        aria-labelledby={`${id}-label ${id}`}
        aria-expanded={open}
        aria-controls={`${id}-dialog`}
        aria-describedby={error ? `${id}-error` : undefined}
        disabled={disabled}
        onClick={openPicker}
        className={cn(
          "flex h-10 w-full items-center gap-3 rounded-md border bg-surface px-3 text-left text-base disabled:cursor-not-allowed disabled:bg-surface-muted disabled:opacity-70",
          error ? "border-danger-600" : open ? "border-primary-600" : "border-border",
        )}
      >
        <CalendarDays className="size-4 shrink-0 text-text-muted" aria-hidden="true" />
        <span
          className={cn(
            "min-w-0 flex-1 truncate font-medium",
            !committed.start && "text-text-muted",
          )}
        >
          {scheduleSummary(committed)}
        </span>
        <ChevronDown className="size-4 shrink-0 text-text-muted" aria-hidden="true" />
      </button>
      {error ? (
        <p id={`${id}-error`} role="alert" className="text-sm text-danger-600">
          {error}
        </p>
      ) : null}

      {open ? (
        <div
          id={`${id}-dialog`}
          role="dialog"
          aria-label="Pilih rentang tanggal dan jam"
          className="mt-1 flex flex-wrap gap-6 rounded-lg border border-border bg-surface p-4 shadow-card"
        >
          <div className="flex min-w-0 flex-1 basis-72 flex-col gap-3">
            <div className="flex items-center justify-between">
              <Button
                type="button"
                variant="ghost"
                size="icon"
                aria-label="Bulan sebelumnya"
                onClick={() => shiftMonth(-1)}
              >
                <ChevronLeft aria-hidden="true" />
              </Button>
              <p className="text-base font-semibold text-text" aria-live="polite">
                {monthLabel(view.year, view.month)}
              </p>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                aria-label="Bulan berikutnya"
                onClick={() => shiftMonth(1)}
              >
                <ChevronRight aria-hidden="true" />
              </Button>
            </div>
            <div className="grid grid-cols-7 gap-0.5 text-center">
              {WEEKDAYS.map((w) => (
                <span key={w} className="text-xs font-semibold leading-8 text-text-muted">
                  {w}
                </span>
              ))}
              {monthGrid(view.year, view.month).map((cell, i) => {
                if (!cell.day) return <span key={`blank-${i}`} aria-hidden="true" />;
                const day = cell.day;
                const isStart = draft.start === day;
                const isEnd = endDay === day && draft.end !== null;
                const inRange = !!(
                  draft.start &&
                  draft.end &&
                  day > draft.start &&
                  day < draft.end
                );
                const past = day < todayKey && !isStart && !isEnd;
                return (
                  <button
                    key={day}
                    type="button"
                    disabled={past}
                    aria-pressed={isStart || isEnd}
                    aria-label={`${dayLongLabel(day)}${isStart ? ", tanggal mulai" : ""}${isEnd ? ", tanggal tutup" : ""}`}
                    onClick={() => setDraft((d) => ({ ...d, ...pickDay(d, day) }))}
                    className={cn(
                      "h-10 rounded-md border border-transparent text-sm font-medium tabular-nums text-text",
                      day === todayKey && "border-neutral-500",
                      inRange && "rounded-none bg-primary-50 text-primary-700",
                      (isStart || isEnd) &&
                        "border-primary-600 bg-primary-600 font-bold text-neutral-0",
                      past
                        ? "cursor-not-allowed text-text-muted opacity-60"
                        : "hover:border-primary-300",
                    )}
                  >
                    {cell.label}
                  </button>
                );
              })}
            </div>
            <p className="text-xs text-text-muted">
              {!draft.start || draft.end
                ? "Klik tanggal mulai, lalu tanggal tutup. Klik dua kali untuk hari yang sama."
                : "Sekarang pilih tanggal tutup."}
            </p>
          </div>

          <div className="flex min-w-0 flex-1 basis-56 flex-col gap-4">
            <div className="flex flex-col gap-1">
              <label htmlFor={`${id}-start-time`} className="text-sm font-medium text-text">
                Jam mulai · {draft.start ? dayLabel(draft.start) : "–"}
              </label>
              <select
                id={`${id}-start-time`}
                value={draft.startTime}
                onChange={(e) => setDraft((d) => ({ ...d, startTime: e.target.value }))}
                className={selectClass}
              >
                {times.map((t) => (
                  <option key={t} value={t}>
                    {t}
                  </option>
                ))}
              </select>
            </div>
            <div className="flex flex-col gap-1">
              <label htmlFor={`${id}-end-time`} className="text-sm font-medium text-text">
                Jam tutup · {endDay ? dayLabel(endDay) : "–"}
              </label>
              <select
                id={`${id}-end-time`}
                value={draft.endTime}
                onChange={(e) => setDraft((d) => ({ ...d, endTime: e.target.value }))}
                aria-invalid={rangeError ? true : undefined}
                className={cn(selectClass, rangeError && "border-danger-600")}
              >
                {times.map((t) => (
                  <option key={t} value={t}>
                    {t}
                  </option>
                ))}
              </select>
            </div>
            {rangeError ? (
              <p role="alert" className="text-sm font-medium text-danger-600">
                {rangeError}
              </p>
            ) : null}
            <div className="mt-auto flex flex-wrap justify-end gap-2">
              {committed.start ? (
                <Button
                  type="button"
                  variant="ghost"
                  className="mr-auto"
                  onClick={() => {
                    onChange({ start_label_at: null, end_label_at: null });
                    setOpen(false);
                    triggerRef.current?.focus();
                  }}
                >
                  Kosongkan
                </Button>
              ) : null}
              <Button type="button" variant="secondary" onClick={() => setOpen(false)}>
                Batal
              </Button>
              <Button type="button" disabled={!draft.start || rangeError !== null} onClick={apply}>
                Terapkan
              </Button>
            </div>
          </div>
        </div>
      ) : null}
    </div>
  );
}
