/**
 * Logika `DateRangePicker` (desain 03, "Jadwal mulai – tutup"): kalender
 * Senin-dulu, pilih tanggal mulai lalu tutup, jam per 30 menit. Jadwal hanya
 * penanda (FR-02); nilai dikirim sebagai ISO UTC dari jam lokal perangkat.
 */

/** "YYYY-MM-DD" (tanggal lokal). */
export type DayKey = string;

export interface DayRange {
  start: DayKey | null;
  end: DayKey | null;
}

export interface CalendarCell {
  /** `null` untuk sel kosong sebelum tanggal 1. */
  day: DayKey | null;
  label: string;
}

const pad = (n: number) => String(n).padStart(2, "0");

export function dayKey(d: Date): DayKey {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function parseDayKey(key: DayKey): Date {
  const [y, m, d] = key.split("-").map(Number);
  return new Date(y ?? 1970, (m ?? 1) - 1, d ?? 1);
}

/** Sel kalender satu bulan (month 0–11), minggu dimulai Senin. */
export function monthGrid(year: number, month: number): CalendarCell[] {
  const first = new Date(year, month, 1);
  const lead = (first.getDay() + 6) % 7; // Minggu = 6
  const days = new Date(year, month + 1, 0).getDate();
  const cells: CalendarCell[] = Array.from({ length: lead }, () => ({ day: null, label: "" }));
  for (let d = 1; d <= days; d++) {
    cells.push({ day: dayKey(new Date(year, month, d)), label: String(d) });
  }
  return cells;
}

/** Klik pertama = mulai; klik kedua (≥ mulai) = tutup; klik sebelum mulai mengulang. */
export function pickDay(range: DayRange, day: DayKey): DayRange {
  if (!range.start || range.end) return { start: day, end: null };
  if (day >= range.start) return { start: range.start, end: day };
  return { start: day, end: null };
}

/** "06.00", "06.30", … "23.30"; `extra` (nilai lama di luar kisi) ikut disisipkan. */
export function timeOptions(extra: readonly (string | null | undefined)[] = []): string[] {
  const set = new Set<string>();
  for (let m = 0; m < 24 * 60; m += 30) set.add(`${pad(Math.floor(m / 60))}.${pad(m % 60)}`);
  for (const e of extra) if (e && /^\d{2}\.\d{2}$/.test(e)) set.add(e);
  return [...set].sort();
}

/** Tanggal + jam lokal → ISO UTC. */
export function combine(day: DayKey, time: string): string {
  const d = parseDayKey(day);
  const [h, m] = time.split(".").map(Number);
  d.setHours(h ?? 0, m ?? 0, 0, 0);
  return d.toISOString();
}

/** ISO → tanggal & jam lokal ("HH.MM"); `null` bila kosong/tidak valid. */
export function splitLocal(iso: string | null | undefined): { day: DayKey; time: string } | null {
  if (!iso) return null;
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return null;
  return { day: dayKey(d), time: `${pad(d.getHours())}.${pad(d.getMinutes())}` };
}

export const RANGE_ORDER_ERROR = "Jam tutup harus setelah jam mulai.";

export interface ScheduleDraft {
  start: DayKey | null;
  end: DayKey | null;
  startTime: string;
  endTime: string;
}

/** Pesan error rentang, atau `null` bila valid. Tutup kosong = hari yang sama. */
export function scheduleError(draft: ScheduleDraft): string | null {
  if (!draft.start) return null;
  const endDay = draft.end ?? draft.start;
  return combine(endDay, draft.endTime) <= combine(draft.start, draft.startTime)
    ? RANGE_ORDER_ERROR
    : null;
}

/** Nilai yang dikirim ke API: `{ start_label_at, end_label_at }`. */
export function scheduleValue(draft: ScheduleDraft): {
  start_label_at: string | null;
  end_label_at: string | null;
} {
  if (!draft.start) return { start_label_at: null, end_label_at: null };
  return {
    start_label_at: combine(draft.start, draft.startTime),
    end_label_at: combine(draft.end ?? draft.start, draft.endTime),
  };
}

const DAY_LABEL = new Intl.DateTimeFormat("id-ID", {
  day: "numeric",
  month: "short",
  year: "numeric",
});
const DAY_LONG = new Intl.DateTimeFormat("id-ID", {
  day: "numeric",
  month: "long",
  year: "numeric",
});
const MONTH_LABEL = new Intl.DateTimeFormat("id-ID", { month: "long", year: "numeric" });

/** "18 Nov 2026". */
export function dayLabel(day: DayKey): string {
  return DAY_LABEL.format(parseDayKey(day));
}

/** "18 November 2026" (untuk `aria-label` sel kalender). */
export function dayLongLabel(day: DayKey): string {
  return DAY_LONG.format(parseDayKey(day));
}

/** "November 2026". */
export function monthLabel(year: number, month: number): string {
  return MONTH_LABEL.format(new Date(year, month, 1));
}

/** Teks tombol pemicu: "18 Nov 2026, 08.00 – 09.30" atau "Pilih tanggal dan jam". */
export function scheduleSummary(draft: ScheduleDraft): string {
  if (!draft.start) return "Pilih tanggal dan jam";
  const end = draft.end && draft.end !== draft.start ? `${dayLabel(draft.end)}, ` : "";
  return `${dayLabel(draft.start)}, ${draft.startTime} – ${end}${draft.endTime}`;
}

/** Draf awal dari nilai API. */
export function draftFromValue(
  start: string | null | undefined,
  end: string | null | undefined,
): ScheduleDraft {
  const s = splitLocal(start);
  const e = splitLocal(end);
  return {
    start: s?.day ?? null,
    end: e?.day ?? null,
    startTime: s?.time ?? "07.00",
    endTime: e?.time ?? "08.30",
  };
}
