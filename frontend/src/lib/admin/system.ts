/** Teks halaman /admin/sistem (ADR-09) dari `GET /admin/system`. */
import type { components } from "@/api/schema";

type SystemResponse = components["schemas"]["SystemResponse"];

/** Backup dianggap terlambat bila lebih tua dari ini (jadwal harian + kelonggaran). */
export const BACKUP_STALE_HOURS = 36;
/** Alarm disk TRD 8. */
export const DISK_WARNING_PERCENT = 75;

const DATE_TIME = new Intl.DateTimeFormat("id-ID", {
  day: "numeric",
  month: "short",
  year: "numeric",
  hour: "2-digit",
  minute: "2-digit",
});

export function formatDateTime(iso: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? "" : DATE_TIME.format(d);
}

/** "12,3 GB" (basis 1024, satu desimal, format Indonesia). */
export function formatBytes(bytes: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const digits = unit === 0 ? 0 : 1;
  return `${value.toLocaleString("id-ID", { maximumFractionDigits: digits, minimumFractionDigits: digits })} ${units[unit]}`;
}

export type BackupHealth = "ok" | "never" | "stale" | "failed" | "unreadable";

export function backupHealth(s: SystemResponse): BackupHealth {
  const { last_success_at, last_failure_at, readable } = s.backup;
  if (!readable) return "unreadable";
  if (last_failure_at && (!last_success_at || last_failure_at > last_success_at)) return "failed";
  if (!last_success_at) return "never";
  const ageHours = (Date.parse(s.server_now) - Date.parse(last_success_at)) / 3_600_000;
  return ageHours > BACKUP_STALE_HOURS ? "stale" : "ok";
}

export const BACKUP_MESSAGES: Record<Exclude<BackupHealth, "ok">, string> = {
  never: "Belum ada backup. Jalankan ./backup.sh di server atau periksa jadwal backup harian.",
  stale: "Backup terakhir lebih dari sehari yang lalu. Periksa jadwal backup harian di server.",
  failed: "Backup terakhir gagal. Periksa log backup di server (/var/log/boemi-backup.log).",
  unreadable:
    "Folder backup tidak terbaca oleh aplikasi. Periksa BACKUP_DIR di .env dan jalankan ulang aplikasi.",
};

export function updateCaption(s: SystemResponse): string {
  switch (s.update.status) {
    case "available":
      return `Versi ${s.update.latest_version ?? "baru"} tersedia`;
    case "up_to_date":
      return "Sudah versi terbaru";
    case "failed":
      return "Gagal memeriksa versi baru";
    case "disabled":
      return "Cek versi baru dimatikan (UPDATE_CHECK=false)";
    case "not_configured":
      return "Cek versi baru belum diatur";
  }
}

export function diskWarning(s: SystemResponse): boolean {
  return (s.disk?.used_percent ?? 0) > DISK_WARNING_PERCENT;
}
