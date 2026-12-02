/** Helper teks/tanggal untuk halaman super admin. */

const DATE_LONG = new Intl.DateTimeFormat("id-ID", {
  weekday: "long",
  day: "numeric",
  month: "short",
  year: "numeric",
});

const DATE_SHORT = new Intl.DateTimeFormat("id-ID", {
  day: "numeric",
  month: "short",
  year: "numeric",
});

/** "Selasa, 17 Nov 2026" untuk subjudul dashboard. */
export function formatLongDate(date: Date): string {
  return DATE_LONG.format(date);
}

/** "17 Nov 2026" dari string ISO (mis. `archived_at`). */
export function formatShortDate(iso: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? "" : DATE_SHORT.format(d);
}

const DATE_TIME_SHORT = new Intl.DateTimeFormat("id-ID", {
  day: "numeric",
  month: "short",
  year: "numeric",
  hour: "2-digit",
  minute: "2-digit",
  hour12: false,
});

/** Kolom "Login terakhir": "21 Nov 2026, 07.41" atau "Belum pernah login". */
export function formatLastLogin(iso: string | null | undefined): string {
  if (!iso) return "Belum pernah login";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "Belum pernah login";
  const parts = Object.fromEntries(DATE_TIME_SHORT.formatToParts(d).map((p) => [p.type, p.value]));
  return `${parts.day} ${parts.month} ${parts.year}, ${parts.hour}.${parts.minute}`;
}

/**
 * Tahun ajaran sekolah Indonesia dimulai Juli: sebelum Juli → `{y-1}/{y}`,
 * selain itu `{y}/{y+1}`. Mengembalikan tahun ajaran berjalan dan berikutnya.
 */
export function academicYears(today: Date = new Date()): { current: string; next: string } {
  const y = today.getFullYear();
  const startYear = today.getMonth() < 6 ? y - 1 : y;
  return { current: `${startYear}/${startYear + 1}`, next: `${startYear + 1}/${startYear + 2}` };
}

/**
 * Usulan username dari nama: huruf kecil, gelar setelah koma dibuang,
 * non-alfanumerik → ".", titik ganda dirapikan.
 */
export function suggestUsername(fullName: string): string {
  const withoutTitles = fullName.split(",")[0] ?? "";
  return withoutTitles
    .toLowerCase()
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/[^a-z0-9]+/g, ".")
    .replace(/\.+/g, ".")
    .replace(/^\.|\.$/g, "")
    .slice(0, 32);
}

/** Nama depan untuk banner "{nama} belum bisa membuat room". */
export function firstName(fullName: string): string {
  return fullName.trim().split(/\s+/)[0] ?? fullName;
}
