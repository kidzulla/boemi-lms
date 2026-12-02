import type {
  MonitorParticipant,
  MonitorParticipantEvent,
  MonitorRoom,
  MonitorSnapshot,
  MonitorStatus,
  SubmitReason,
  ViolationKind,
} from "@/api/client";

/**
 * Logika murni dashboard pengawas (S11, docs/TRD.md 6.11): status tampilan,
 * urutan baris, filter kolom, pencarian nama, dan deteksi pelanggaran baru
 * untuk bunyi + toast (FR-61). Semua filter dan urutan berjalan di klien.
 */

/**
 * Status yang ditampilkan. "Perlu ditegur" = sedang mengerjakan dengan
 * pelanggaran aktif; "Kesempatan terakhir" = satu pelanggaran lagi mengirim
 * jawaban, hanya untuk room dengan batas di atas 2 (FR-74). Dengan batas
 * bawaan 2 statusnya tetap "Perlu ditegur" seperti sebelum S15.
 */
export type DisplayStatus = "last_chance" | "attention" | MonitorStatus;

export function displayStatus(
  p: Pick<MonitorParticipant, "status" | "needs_attention"> & { last_chance?: boolean },
): DisplayStatus {
  if (p.last_chance) return "last_chance";
  return p.needs_attention ? "attention" : p.status;
}

export const DISPLAY_STATUS_LABEL: Record<DisplayStatus, string> = {
  last_chance: "Kesempatan terakhir",
  attention: "Perlu ditegur",
  in_progress: "Sedang mengerjakan",
  not_started: "Belum mulai",
  submitted: "Sudah mengirim",
  not_taken: "Tidak mengerjakan",
};

/** Urutan status (FR-58), juga urutan pilihan filter Status. */
export const DISPLAY_STATUS_ORDER: DisplayStatus[] = [
  "last_chance",
  "attention",
  "in_progress",
  "not_started",
  "submitted",
  "not_taken",
];

/** Cara kirim untuk "Sudah mengirim · {cara submit}". */
export const MONITOR_SUBMIT_REASON_LABEL: Record<SubmitReason, string> = {
  manual: "Dikirim siswa",
  time_up: "Waktu habis",
  focus_violation: "Pelanggaran fokus",
  room_closed: "Room ditutup",
};

export const VIOLATION_KIND_LABEL: Record<ViolationKind, string> = {
  tab_hidden: "Pindah tab",
  window_blur: "Jendela tidak aktif",
  page_closed: "Tutup halaman",
};

/** Sisa detik menurut jam server: `deadline_at − (server_now + waktu sejak diambil)`. */
export function remainingSeconds(
  deadlineAt: string | null | undefined,
  serverNow: string,
  elapsedMs: number,
): number | null {
  if (!deadlineAt) return null;
  const ms = Date.parse(deadlineAt) - (Date.parse(serverNow) + elapsedMs);
  return Math.max(0, Math.floor(ms / 1000));
}

/** "mm:ss" (atau "h:mm:ss" bila ≥ 1 jam). */
export function formatCountdown(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = s % 60;
  const pad = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${pad(m)}:${pad(sec)}` : `${pad(m)}:${pad(sec)}`;
}

/** Jam kejadian "09.17" (jam perangkat), bukan "x menit lalu" (DESIGN_SYSTEM 5.2). */
export function formatClock(iso: string | null | undefined): string {
  if (!iso) return "–";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "–";
  return `${String(d.getHours()).padStart(2, "0")}.${String(d.getMinutes()).padStart(2, "0")}`;
}

/**
 * "Pindah tab · 09.17" selama siswa masih mengerjakan; "Terakhir · 09.05"
 * bila jawabannya sudah terkirim; `null` bila belum ada pelanggaran.
 */
export function violationLabel(
  p: Pick<
    MonitorParticipant,
    "last_violation_kind" | "last_violation_at" | "violation_count" | "status"
  >,
): string | null {
  if (p.violation_count === 0 || !p.last_violation_kind) return null;
  const what = p.status === "submitted" ? "Terakhir" : VIOLATION_KIND_LABEL[p.last_violation_kind];
  return `${what} · ${formatClock(p.last_violation_at)}`;
}

/** Satu siswa bisa ada di dua room: kunci baris = room + siswa. */
export function rowKey(p: Pick<MonitorParticipant, "room_code" | "student_id">): string {
  return `${p.room_code}:${p.student_id}`;
}

/**
 * Urutan 6.11: Perlu ditegur → Sedang mengerjakan (sisa terkecil) → Belum
 * mulai → Sudah mengirim → Tidak mengerjakan; sama dengan nama.
 */
export function sortParticipants(rows: MonitorParticipant[]): MonitorParticipant[] {
  const rank = (p: MonitorParticipant) => DISPLAY_STATUS_ORDER.indexOf(displayStatus(p));
  return [...rows].sort((a, b) => {
    const byRank = rank(a) - rank(b);
    if (byRank !== 0) return byRank;
    if (a.status === "in_progress" && b.status === "in_progress") {
      const da = a.deadline_at ? Date.parse(a.deadline_at) : Number.POSITIVE_INFINITY;
      const db = b.deadline_at ? Date.parse(b.deadline_at) : Number.POSITIVE_INFINITY;
      if (da !== db) return da - db;
    }
    return a.full_name.localeCompare(b.full_name, "id", { sensitivity: "base" });
  });
}

/** Kolom yang bisa difilter (FR-62). */
export type FilterColumn = "class" | "room" | "exam" | "status";

export const FILTER_COLUMN_LABEL: Record<FilterColumn, string> = {
  class: "Kelas",
  room: "Room ID",
  exam: "Ujian",
  status: "Status",
};

export const FILTER_COLUMNS: FilterColumn[] = ["class", "room", "exam", "status"];

/** Nilai terpilih per kolom; kosong = semua. */
export type MonitorFilters = Record<FilterColumn, string[]>;

export const EMPTY_FILTERS: MonitorFilters = { class: [], room: [], exam: [], status: [] };

/** Siswa tanpa kelas tampil "–" dan difilter dengan nilai ini. */
export const NO_CLASS = "–";

export interface RowContext {
  /** Judul ujian per Room ID (dari `rooms[]` snapshot). */
  titles: Record<string, string>;
}

export function columnValue(p: MonitorParticipant, column: FilterColumn, ctx: RowContext): string {
  switch (column) {
    case "class":
      return p.class_name ?? NO_CLASS;
    case "room":
      return p.room_code;
    case "exam":
      return ctx.titles[p.room_code] ?? p.room_code;
    case "status":
      return displayStatus(p);
  }
}

export function titlesOf(rooms: MonitorRoom[]): Record<string, string> {
  const out: Record<string, string> = {};
  for (const r of rooms) if (r.title) out[r.code] = r.title;
  return out;
}

function matchesName(p: MonitorParticipant, query: string): boolean {
  const q = query.trim().toLocaleLowerCase("id");
  return q === "" || p.full_name.toLocaleLowerCase("id").includes(q);
}

/** Baris yang lolos filter kolom dan pencarian nama. `except` mengabaikan satu kolom. */
export function applyFilters(
  rows: MonitorParticipant[],
  filters: MonitorFilters,
  query: string,
  ctx: RowContext,
  except?: FilterColumn,
): MonitorParticipant[] {
  return rows.filter(
    (p) =>
      matchesName(p, query) &&
      FILTER_COLUMNS.every(
        (c) =>
          c === except || filters[c].length === 0 || filters[c].includes(columnValue(p, c, ctx)),
      ),
  );
}

export interface FilterOption {
  value: string;
  label: string;
  count: number;
}

/**
 * Pilihan untuk satu kolom: semua nilai yang ada di data, dengan jumlah siswa
 * yang cocok dengan filter kolom lain. Nilai terpilih tetap tampil walau 0.
 */
export function filterOptions(
  rows: MonitorParticipant[],
  column: FilterColumn,
  filters: MonitorFilters,
  query: string,
  ctx: RowContext,
): FilterOption[] {
  const scoped = applyFilters(rows, filters, query, ctx, column);
  const counts = new Map<string, number>();
  for (const p of rows) counts.set(columnValue(p, column, ctx), 0);
  for (const v of filters[column]) counts.set(v, counts.get(v) ?? 0);
  for (const p of scoped) {
    const v = columnValue(p, column, ctx);
    counts.set(v, (counts.get(v) ?? 0) + 1);
  }
  const options = [...counts.entries()].map(([value, count]) => ({
    value,
    count,
    label: column === "status" ? DISPLAY_STATUS_LABEL[value as DisplayStatus] : value,
  }));
  if (column === "status") {
    return options.sort(
      (a, b) =>
        DISPLAY_STATUS_ORDER.indexOf(a.value as DisplayStatus) -
        DISPLAY_STATUS_ORDER.indexOf(b.value as DisplayStatus),
    );
  }
  return options.sort((a, b) => a.label.localeCompare(b.label, "id", { numeric: true }));
}

export function activeFilterCount(filters: MonitorFilters): number {
  return FILTER_COLUMNS.reduce((n, c) => n + filters[c].length, 0);
}

/** Label chip filter aktif: "Kelas: 8A", "Status: Perlu ditegur". */
export function chipLabel(column: FilterColumn, value: string): string {
  const shown = column === "status" ? DISPLAY_STATUS_LABEL[value as DisplayStatus] : value;
  return `${FILTER_COLUMN_LABEL[column]}: ${shown}`;
}

/**
 * Siswa yang `violation_count`-nya naik sejak snapshot sebelumnya dan sedang
 * tampil (lolos filter, FR-61). Snapshot pertama tidak memicu apa pun.
 */
export function newViolations(
  previous: MonitorParticipant[] | undefined,
  next: MonitorParticipant[],
  visibleKeys: Set<string>,
): MonitorParticipant[] {
  if (!previous) return [];
  const before = new Map(previous.map((p) => [rowKey(p), p.violation_count]));
  return next.filter((p) => {
    const old = before.get(rowKey(p));
    return old !== undefined && p.violation_count > old && visibleKeys.has(rowKey(p));
  });
}

/** "Ditutup guru 10.42 · tidak diperbarui lagi" (FR-64). */
export function closedRoomNote(closedAt: string | null | undefined): string {
  return `Ditutup guru ${formatClock(closedAt)} · tidak diperbarui lagi`;
}

// ---------- S13: pembaruan real-time (docs/TRD.md 6.11) ----------

/**
 * Event `participant`: baris siswa diganti (atau ditambah) berdasarkan
 * room + siswa. Siswa yang baru masuk menaikkan "{n} siswa sudah masuk".
 * Room yang sudah ditutup tidak diperbarui lagi (FR-64).
 */
export function applyParticipantEvent(
  snapshot: MonitorSnapshot,
  event: MonitorParticipantEvent,
): MonitorSnapshot {
  const next = event.item;
  const room = snapshot.rooms.find((r) => r.code === next.room_code);
  if (!room || room.status !== "active") return snapshot;
  const key = rowKey(next);
  const index = snapshot.items.findIndex((p) => rowKey(p) === key);
  const before = index >= 0 ? snapshot.items[index] : undefined;
  const items =
    index >= 0 ? snapshot.items.map((p, i) => (i === index ? next : p)) : [...snapshot.items, next];
  const entered = !before?.started_at && Boolean(next.started_at);
  return {
    server_now: event.server_now,
    rooms: entered
      ? snapshot.rooms.map((r) =>
          r.code === room.code ? { ...r, entered_count: r.entered_count + 1 } : r,
        )
      : snapshot.rooms,
    items,
  };
}

/**
 * Event `room_closed`: data room itu diganti dengan snapshot satu room yang
 * baru dimuat (status Ditutup, data terakhir); room lain tetap.
 */
export function mergeRoomSnapshot(
  snapshot: MonitorSnapshot,
  code: string,
  fresh: MonitorSnapshot,
): MonitorSnapshot {
  const room = fresh.rooms.find((r) => r.code === code);
  return {
    server_now: fresh.server_now,
    rooms: room ? snapshot.rooms.map((r) => (r.code === code ? room : r)) : snapshot.rooms,
    items: [
      ...snapshot.items.filter((p) => p.room_code !== code),
      ...fresh.items.filter((p) => p.room_code === code),
    ],
  };
}
