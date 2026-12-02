import { queryOptions } from "@tanstack/react-query";

import { ApiError, api, errorMessage } from "@/api/client";
import { unwrap } from "@/lib/admin/queries";

/** Snapshot dipolling tiap 10 detik saat SSE tidak tersedia (docs/TRD.md 6.11, FR-60). */
export const SNAPSHOT_REFRESH_MS = 10_000;

export const monitorKeys = {
  all: ["monitor"] as const,
  snapshot: (codes: string[]) => ["monitor", "snapshot", codes.join(",")] as const,
};

/** `GET /monitor/snapshot?codes=`. */
export async function fetchSnapshot(codes: readonly string[]) {
  return unwrap(
    await api.GET("/monitor/snapshot", { params: { query: { codes: codes.join(",") } } }),
  );
}

/**
 * Snapshot semua room di daftar. Saat stream SSE hidup (S13) query ini
 * dimatikan dan cache-nya diisi stream (`useMonitorStream`).
 */
export const snapshotQueryOptions = (codes: string[]) =>
  queryOptions({
    queryKey: monitorKeys.snapshot(codes),
    queryFn: () => fetchSnapshot(codes),
    enabled: codes.length > 0,
    refetchInterval: SNAPSHOT_REFRESH_MS,
    refetchIntervalInBackground: true,
    staleTime: 0,
    // Data lama tetap tampil saat daftar room berubah, sampai snapshot baru datang.
    placeholderData: (previous) => previous,
  });

/** `GET /monitor/rooms/{code}`: validasi Room ID saat Tambah room (FR-55). */
export async function fetchMonitorRoom(code: string) {
  return unwrap(await api.GET("/monitor/rooms/{code}", { params: { path: { code } } }));
}

export const ROOM_UNAVAILABLE_MESSAGE = "Room tidak tersedia";
export const ROOM_GONE_MESSAGE = "Room tidak tersedia lagi";

/** Pesan di pop-up Tambah room (docs/DESIGN_SYSTEM.md 7). */
export function addRoomErrorMessage(error: unknown): string {
  if (error instanceof ApiError) {
    if (error.code === "ROOM_UNAVAILABLE") return ROOM_UNAVAILABLE_MESSAGE;
    if (error.code === "RATE_LIMITED") {
      return "Terlalu sering mencoba. Tunggu sebentar lalu coba lagi.";
    }
  }
  return errorMessage(error);
}
