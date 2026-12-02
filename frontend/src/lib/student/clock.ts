/**
 * Timer dari waktu server (docs/TRD.md 6.8, FR-24): selisih `server_now`
 * dengan jam perangkat dihitung sekali, lalu hitung mundur ke `deadline_at`
 * memakai selisih itu. Jam perangkat yang salah tidak berpengaruh.
 */

/** `server_now - Date.now()` dalam ms; positif bila jam perangkat tertinggal. */
export function serverOffset(serverNowIso: string, deviceNowMs: number = Date.now()): number {
  const server = Date.parse(serverNowIso);
  return Number.isNaN(server) ? 0 : server - deviceNowMs;
}

/** Sisa waktu (ms, ≥ 0) ke `deadline_at` menurut jam server. */
export function remainingMs(
  deadlineIso: string,
  offset: number,
  deviceNowMs: number = Date.now(),
): number {
  const deadline = Date.parse(deadlineIso);
  if (Number.isNaN(deadline)) return 0;
  return Math.max(0, deadline - (deviceNowMs + offset));
}

const pad = (n: number) => String(n).padStart(2, "0");

/** "mm:ss", atau "h:mm:ss" bila ≥ 1 jam; dibulatkan ke atas supaya 0 hanya saat habis. */
export function formatCountdown(ms: number): string {
  const total = Math.max(0, Math.ceil(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
}

export const WARNING_THRESHOLD_MS = 5 * 60 * 1000;
export const URGENT_THRESHOLD_MS = 60 * 1000;
