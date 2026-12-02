import { useMutation, useQueryClient, type QueryClient } from "@tanstack/react-query";

import {
  ApiError,
  api,
  type ApiErrorBody,
  type CreateRoomRequest,
  type QuestionInputBody,
  type ReorderQuestionsRequest,
  type UpdateRoomRequest,
} from "@/api/client";
import { unwrap, unwrapVoid } from "@/lib/admin/queries";
import { resultsXlsxUrl, teacherKeys } from "./queries";

function invalidate(qc: QueryClient, ...keys: readonly (readonly string[])[]) {
  for (const key of keys) void qc.invalidateQueries({ queryKey: key });
}

function afterQuestionChange(qc: QueryClient, roomId: string) {
  invalidate(
    qc,
    teacherKeys.questions(roomId),
    teacherKeys.preview(roomId),
    teacherKeys.room(roomId),
    teacherKeys.roomsAll,
  );
}

// ---------- Room ----------

export function useCreateRoom() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: CreateRoomRequest) =>
      unwrap(await api.POST("/teacher/rooms", { body })),
    onSuccess: (room) => {
      qc.setQueryData(teacherKeys.room(room.id), room);
      invalidate(qc, teacherKeys.roomsAll);
    },
  });
}

export function useUpdateRoom() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ id, body }: { id: string; body: UpdateRoomRequest }) =>
      unwrap(await api.PATCH("/teacher/rooms/{id}", { params: { path: { id } }, body })),
    onSuccess: (room) => {
      qc.setQueryData(teacherKeys.room(room.id), room);
      invalidate(qc, teacherKeys.roomsAll, teacherKeys.preview(room.id));
    },
  });
}

// ---------- Batas pelanggaran fokus & amnesti (S15, ADR-19) ----------

/** Naikkan batas pelanggaran room Aktif (FR-69). */
export function useRaiseFocusLimit() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ id, limit }: { id: string; limit: number }) =>
      unwrap(
        await api.PUT("/teacher/rooms/{id}/focus-limit", {
          params: { path: { id } },
          body: { max_focus_violations: limit },
        }),
      ),
    onSuccess: (room) => {
      qc.setQueryData(teacherKeys.room(room.id), room);
      invalidate(
        qc,
        teacherKeys.roomsAll,
        teacherKeys.progress(room.id),
        teacherKeys.results(room.id),
        teacherKeys.preview(room.id),
      );
    },
  });
}

/** Amnesti satu siswa (FR-71, FR-72); daftar progres dimuat ulang segera. */
export function useGrantAmnesty(roomId: string) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (attemptId: string) =>
      unwrap(
        await api.POST("/teacher/rooms/{id}/attempts/{attempt_id}/amnesty", {
          params: { path: { id: roomId, attempt_id: attemptId } },
        }),
      ),
    onSettled: () => {
      invalidate(
        qc,
        teacherKeys.progress(roomId),
        teacherKeys.results(roomId),
        teacherKeys.room(roomId),
      );
    },
  });
}

// ---------- Status room (S4) ----------

function afterStatusChange(qc: QueryClient, room: { id: string }) {
  qc.setQueryData(teacherKeys.room(room.id), room);
  invalidate(
    qc,
    teacherKeys.roomsAll,
    teacherKeys.questions(room.id),
    teacherKeys.preview(room.id),
  );
}

/** Draf → Aktif; gagal `ROOM_NOT_READY` membawa `ApiError.problems`. */
export function useActivateRoom() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/teacher/rooms/{id}/activate", { params: { path: { id } } })),
    onSuccess: (room) => afterStatusChange(qc, room),
  });
}

/** Aktif → Draf, hanya bila belum ada siswa yang mulai. */
export function useDeactivateRoom() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/teacher/rooms/{id}/deactivate", { params: { path: { id } } })),
    onSuccess: (room) => afterStatusChange(qc, room),
  });
}

/** Aktif → Ditutup; jawaban siswa yang masih berjalan dikirim otomatis. */
export function useCloseRoom() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/teacher/rooms/{id}/close", { params: { path: { id } } })),
    onSuccess: (res) => afterStatusChange(qc, res.room),
  });
}

/** Salin room menjadi Draf baru dengan Room ID baru (FR-10). */
export function useDuplicateRoom() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/teacher/rooms/{id}/duplicate", { params: { path: { id } } })),
    onSuccess: (room) => {
      qc.setQueryData(teacherKeys.room(room.id), room);
      invalidate(qc, teacherKeys.roomsAll);
    },
  });
}

// ---------- Soal ----------

export function useCreateQuestion(roomId: string) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: QuestionInputBody) =>
      unwrap(
        await api.POST("/teacher/rooms/{id}/questions", {
          params: { path: { id: roomId } },
          body,
        }),
      ),
    onSuccess: () => afterQuestionChange(qc, roomId),
  });
}

export function useUpdateQuestion(roomId: string) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ qid, body }: { qid: string; body: QuestionInputBody }) =>
      unwrap(
        await api.PATCH("/teacher/rooms/{id}/questions/{qid}", {
          params: { path: { id: roomId, qid } },
          body,
        }),
      ),
    onSuccess: () => afterQuestionChange(qc, roomId),
  });
}

export function useDeleteQuestion(roomId: string) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (qid: string) =>
      unwrapVoid(
        await api.DELETE("/teacher/rooms/{id}/questions/{qid}", {
          params: { path: { id: roomId, qid } },
        }),
      ),
    onSuccess: () => afterQuestionChange(qc, roomId),
  });
}

export function useReorderQuestions(roomId: string) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: ReorderQuestionsRequest) =>
      unwrap(
        await api.PUT("/teacher/rooms/{id}/questions/order", {
          params: { path: { id: roomId } },
          body,
        }),
      ),
    onSuccess: (list) => {
      qc.setQueryData(teacherKeys.questions(roomId), list);
      invalidate(qc, teacherKeys.preview(roomId), teacherKeys.room(roomId), teacherKeys.roomsAll);
    },
  });
}

// ---------- Gambar ----------

/** openapi-fetch: body multipart dikirim sebagai `FormData` dengan satu field `file`. */
const multipart = (file: File) => ({
  body: { file: file as unknown as string },
  bodySerializer: (b: { file: unknown }) => {
    const fd = new FormData();
    fd.append("file", b.file as File);
    return fd;
  },
});

/** Unggah gambar soal/opsi; hasilnya `image_key` + URL bertanda tangan. */
export function useUploadImage() {
  return useMutation({
    mutationFn: async (file: File) => unwrap(await api.POST("/uploads/images", multipart(file))),
  });
}

// ---------- Rekap .xlsx (S8, desain 09) ----------

/** `nilai-ABC123-ulangan-20261118.xlsx` dari header `Content-Disposition`. */
export function exportFileName(disposition: string | null, fallback: string): string {
  const match = disposition?.match(/filename\*?=(?:UTF-8'')?"?([^";]+)"?/i);
  if (!match?.[1]) return fallback;
  try {
    return decodeURIComponent(match[1]);
  } catch {
    return match[1];
  }
}

/**
 * Unduh rekap `.xlsx` lewat `fetch` (cookie sesi ikut) lalu simpan sebagai file,
 * supaya halaman bisa menampilkan "Menyiapkan rekap…" dan "Rekap diunduh".
 * Error server (mis. `429 RATE_LIMITED` saat ekspor lain berjalan) menjadi `ApiError`.
 */
export function useDownloadResults() {
  return useMutation({
    mutationFn: async (roomId: string): Promise<{ fileName: string }> => {
      let res: Response;
      try {
        res = await fetch(resultsXlsxUrl(roomId), { credentials: "same-origin" });
      } catch {
        throw new ApiError(0, undefined);
      }
      if (!res.ok) {
        const body = (await res.json().catch(() => undefined)) as ApiErrorBody | undefined;
        throw new ApiError(res.status, body);
      }
      const fileName = exportFileName(res.headers.get("Content-Disposition"), "rekap-nilai.xlsx");
      const url = URL.createObjectURL(await res.blob());
      const a = document.createElement("a");
      a.href = url;
      a.download = fileName;
      document.body.appendChild(a);
      a.click();
      a.remove();
      window.setTimeout(() => URL.revokeObjectURL(url), 1000);
      return { fileName };
    },
  });
}
