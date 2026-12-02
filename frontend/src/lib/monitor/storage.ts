import { isRoomCodeShape, normalizeRoomCode } from "@/lib/student/room-code";

/**
 * Daftar "Room yang diawasi" disimpan di perangkat pemantau, bukan di server
 * (docs/TRD.md 4): kunci `boemi.monitor.rooms`, isinya peta id pengguna →
 * daftar Room ID, supaya dua akun di satu browser tidak saling melihat.
 * Bunyi peringatan juga diingat per perangkat (FR-61).
 */
export const MONITOR_ROOMS_KEY = "boemi.monitor.rooms";
export const MONITOR_SOUND_KEY = "boemi.monitor.sound";

/** Batas bawaan `MONITOR_MAX_ROOMS` (server menolak lebih dari ini dengan 422). */
export const MONITOR_MAX_ROOMS = 10;

type Stored = Record<string, string[]>;

function readAll(): Stored {
  try {
    const raw = window.localStorage.getItem(MONITOR_ROOMS_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    return parsed && typeof parsed === "object" && !Array.isArray(parsed) ? (parsed as Stored) : {};
  } catch {
    return {};
  }
}

/** Room ID tersimpan untuk satu pengguna; nilai rusak dibuang. */
export function loadRooms(userId: string): string[] {
  const list = readAll()[userId];
  if (!Array.isArray(list)) return [];
  const out: string[] = [];
  for (const v of list) {
    if (typeof v !== "string") continue;
    const code = normalizeRoomCode(v);
    if (isRoomCodeShape(code) && !out.includes(code)) out.push(code);
  }
  return out.slice(0, MONITOR_MAX_ROOMS);
}

export function saveRooms(userId: string, codes: string[]): void {
  try {
    const all = readAll();
    if (codes.length === 0) delete all[userId];
    else all[userId] = codes;
    window.localStorage.setItem(MONITOR_ROOMS_KEY, JSON.stringify(all));
  } catch {
    // Penyimpanan penuh/diblokir: daftar tetap berlaku selama halaman terbuka.
  }
}

/** Bunyi menyala kecuali pernah dimatikan di perangkat ini. */
export function loadSoundOn(): boolean {
  try {
    return window.localStorage.getItem(MONITOR_SOUND_KEY) !== "off";
  } catch {
    return true;
  }
}

export function saveSoundOn(on: boolean): void {
  try {
    window.localStorage.setItem(MONITOR_SOUND_KEY, on ? "on" : "off");
  } catch {
    // Abaikan: pilihan tetap berlaku selama halaman terbuka.
  }
}
