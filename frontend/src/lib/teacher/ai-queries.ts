import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import {
  api,
  type AiBatchQuestionsRequest,
  type AiGenerateParams,
  type AiGenerationResponse,
} from "@/api/client";
import { unwrap } from "@/lib/admin/queries";
import { teacherKeys } from "./queries";

/**
 * Lapisan data "Buat soal dengan AI" (S19). Provider hanya dipanggil server di
 * tugas latar; klien mendaftar, polling mengikuti `poll_after_ms`, lalu
 * menyimpan draf yang diterima lewat simpan banyak (docs/TRD.md 5, 6.14).
 */
export const aiKeys = {
  status: (roomId: string) => ["teacher", "ai-status", roomId] as const,
  generation: (roomId: string, generationId: string) =>
    ["teacher", "ai-generation", roomId, generationId] as const,
};

export const aiStatusQueryOptions = (roomId: string) =>
  queryOptions({
    queryKey: aiKeys.status(roomId),
    queryFn: async () =>
      unwrap(await api.GET("/teacher/rooms/{id}/ai-status", { params: { path: { id: roomId } } })),
    staleTime: 0,
  });

/** Polling berhenti sendiri saat server tidak lagi mengirim `poll_after_ms`. */
export const generationQueryOptions = (roomId: string, generationId: string) =>
  queryOptions({
    queryKey: aiKeys.generation(roomId, generationId),
    queryFn: async () =>
      unwrap(
        await api.GET("/teacher/rooms/{id}/ai-generations/{gid}", {
          params: { path: { id: roomId, gid: generationId } },
        }),
      ),
    refetchInterval: (query) => query.state.data?.poll_after_ms ?? false,
    staleTime: 0,
  });

export function useStartGeneration(roomId: string) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: AiGenerateParams) =>
      unwrap(
        await api.POST("/teacher/rooms/{id}/ai-generations", {
          params: { path: { id: roomId } },
          body,
        }),
      ),
    onSuccess: (generation) => {
      qc.setQueryData(aiKeys.generation(roomId, generation.id), generation);
      void qc.invalidateQueries({ queryKey: aiKeys.status(roomId) });
    },
  });
}

type GenerationAction = "confirm" | "cancel" | "discard";

/** Konfirmasi Sebagian relevan, Batalkan, dan Buang draf: semuanya menjawab keadaan terbaru. */
export function useGenerationAction(roomId: string, action: GenerationAction) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (generationId: string): Promise<AiGenerationResponse> => {
      const params = { params: { path: { id: roomId, gid: generationId } } };
      if (action === "confirm") {
        return unwrap(await api.POST("/teacher/rooms/{id}/ai-generations/{gid}/confirm", params));
      }
      if (action === "cancel") {
        return unwrap(await api.POST("/teacher/rooms/{id}/ai-generations/{gid}/cancel", params));
      }
      return unwrap(await api.POST("/teacher/rooms/{id}/ai-generations/{gid}/discard", params));
    },
    onSuccess: (generation) => {
      qc.setQueryData(aiKeys.generation(roomId, generation.id), generation);
      void qc.invalidateQueries({ queryKey: aiKeys.status(roomId) });
    },
  });
}

/** Simpan ke room: semua soal tersimpan atau tidak sama sekali (FR-95, FR-98). */
export function useSaveDrafts(roomId: string) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: AiBatchQuestionsRequest) =>
      unwrap(
        await api.POST("/teacher/rooms/{id}/questions/batch", {
          params: { path: { id: roomId } },
          body,
        }),
      ),
    onSuccess: (_saved, body) => {
      for (const key of [
        teacherKeys.questions(roomId),
        teacherKeys.preview(roomId),
        teacherKeys.room(roomId),
        teacherKeys.roomsAll,
        aiKeys.status(roomId),
      ]) {
        void qc.invalidateQueries({ queryKey: key });
      }
      if (body.generation_id) {
        void qc.invalidateQueries({ queryKey: aiKeys.generation(roomId, body.generation_id) });
      }
    },
  });
}
