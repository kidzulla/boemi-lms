import { queryOptions } from "@tanstack/react-query";

import { api, type HistoryStatus } from "@/api/client";
import { unwrap } from "@/lib/admin/queries";

export const studentKeys = {
  all: ["student"] as const,
  room: (code: string) => ["student", "room", code] as const,
  attemptState: (attemptId: string) => ["student", "attempt-state", attemptId] as const,
  history: (status?: HistoryStatus) => ["student", "history", status ?? "all"] as const,
  historyDetail: (roomId: string) => ["student", "history", "detail", roomId] as const,
};

/** Halaman info room (FR-18–FR-21): 404/409 langsung ditampilkan, jangan diulang. */
export const roomInfoQueryOptions = (code: string) =>
  queryOptions({
    queryKey: studentKeys.room(code),
    queryFn: async () =>
      unwrap(await api.GET("/student/rooms/{code}", { params: { path: { code } } })),
    retry: false,
    staleTime: 0,
  });

/** Sinkron timer tiap 60 detik (docs/TRD.md 6.8). */
export const attemptStateQueryOptions = (attemptId: string, sessionId: string) =>
  queryOptions({
    queryKey: studentKeys.attemptState(attemptId),
    queryFn: async () =>
      unwrap(
        await api.GET("/student/attempts/{id}/state", {
          params: { path: { id: attemptId }, header: { "X-Attempt-Session": sessionId } },
        }),
      ),
    refetchInterval: 60_000,
    refetchIntervalInBackground: true,
    retry: false,
    staleTime: 0,
  });

/** Riwayat Ujian (FR-31, FR-37): `status` kosong = semua. */
export const historyQueryOptions = (status?: HistoryStatus) =>
  queryOptions({
    queryKey: studentKeys.history(status),
    queryFn: async () =>
      unwrap(await api.GET("/student/history", { params: { query: { status } } })),
  });

/** Detail hasil (FR-38): 404 langsung ditampilkan, jangan diulang. */
export const historyDetailQueryOptions = (roomId: string) =>
  queryOptions({
    queryKey: studentKeys.historyDetail(roomId),
    queryFn: async () =>
      unwrap(
        await api.GET("/student/history/{room_id}", { params: { path: { room_id: roomId } } }),
      ),
    retry: false,
  });
