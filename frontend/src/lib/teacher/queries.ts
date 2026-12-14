import { queryOptions } from "@tanstack/react-query";

import type { operations } from "@/api/schema";
import { api } from "@/api/client";
import { unwrap } from "@/lib/admin/queries";

export type RoomListParams = NonNullable<operations["teacher_rooms_list"]["parameters"]["query"]>;

export const teacherKeys = {
  all: ["teacher"] as const,
  assignments: ["teacher", "assignments"] as const,
  roomsAll: ["teacher", "rooms"] as const,
  rooms: (params: RoomListParams) => ["teacher", "rooms", params] as const,
  room: (id: string) => ["teacher", "room", id] as const,
  questions: (roomId: string) => ["teacher", "questions", roomId] as const,
  preview: (roomId: string) => ["teacher", "preview", roomId] as const,
  progress: (roomId: string) => ["teacher", "progress", roomId] as const,
  results: (roomId: string) => ["teacher", "results", roomId] as const,
};

/** Tab Progres diperbarui otomatis tiap 30 detik (FR-40, docs/TRD.md 8). */
export const PROGRESS_REFRESH_MS = 30_000;

export const assignmentsQueryOptions = queryOptions({
  queryKey: teacherKeys.assignments,
  queryFn: async () => unwrap(await api.GET("/teacher/assignments")),
  staleTime: 60_000,
});

export const roomsQueryOptions = (params: RoomListParams) =>
  queryOptions({
    queryKey: teacherKeys.rooms(params),
    queryFn: async () => unwrap(await api.GET("/teacher/rooms", { params: { query: params } })),
  });

export const roomQueryOptions = (id: string) =>
  queryOptions({
    queryKey: teacherKeys.room(id),
    queryFn: async () => unwrap(await api.GET("/teacher/rooms/{id}", { params: { path: { id } } })),
  });

export const questionsQueryOptions = (roomId: string) =>
  queryOptions({
    queryKey: teacherKeys.questions(roomId),
    queryFn: async () =>
      unwrap(await api.GET("/teacher/rooms/{id}/questions", { params: { path: { id: roomId } } })),
  });

/** Kop sekolah untuk ekspor soal (S21, FR-109). */
export const letterheadQueryOptions = queryOptions({
  queryKey: ["teacher", "school-letterhead"] as const,
  queryFn: async () => unwrap(await api.GET("/teacher/school-letterhead")),
  staleTime: 60_000,
});

/** URL gambar bertanda tangan berlaku 15 menit: jangan di-cache lebih lama. */
export const previewQueryOptions = (roomId: string) =>
  queryOptions({
    queryKey: teacherKeys.preview(roomId),
    queryFn: async () =>
      unwrap(await api.GET("/teacher/rooms/{id}/preview", { params: { path: { id: roomId } } })),
    staleTime: 0,
  });

export const progressQueryOptions = (roomId: string) =>
  queryOptions({
    queryKey: teacherKeys.progress(roomId),
    queryFn: async () =>
      unwrap(await api.GET("/teacher/rooms/{id}/progress", { params: { path: { id: roomId } } })),
    refetchInterval: PROGRESS_REFRESH_MS,
    staleTime: 0,
  });

export const resultsQueryOptions = (roomId: string) =>
  queryOptions({
    queryKey: teacherKeys.results(roomId),
    queryFn: async () =>
      unwrap(await api.GET("/teacher/rooms/{id}/results", { params: { path: { id: roomId } } })),
    staleTime: 0,
    retry: false,
  });

/** Unduh rekap .xlsx lewat GET biasa: cookie sesi ikut, tidak butuh header CSRF. */
export function resultsXlsxUrl(roomId: string): string {
  return `/api/v1/teacher/rooms/${encodeURIComponent(roomId)}/results.xlsx`;
}
