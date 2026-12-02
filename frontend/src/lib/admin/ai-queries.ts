import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import {
  api,
  type AiConfigResponse,
  type AiTestRequest,
  type AiUsagePeriod,
  type SaveAiConfigRequest,
} from "@/api/client";

import { unwrap } from "./queries";

/** Query dan mutasi `/admin/ai*` (S16, docs/TRD.md 5). API key hanya pernah dikirim, tidak pernah diterima. */
export const aiKeys = {
  all: ["admin", "ai"] as const,
  config: ["admin", "ai", "config"] as const,
  usage: (period: AiUsagePeriod) => ["admin", "ai", "usage", period] as const,
};

export const aiConfigQueryOptions = queryOptions({
  queryKey: aiKeys.config,
  queryFn: async () => unwrap(await api.GET("/admin/ai")),
  staleTime: 30_000,
});

export const aiUsageQueryOptions = (period: AiUsagePeriod) =>
  queryOptions({
    queryKey: aiKeys.usage(period),
    queryFn: async () =>
      unwrap(await api.GET("/admin/ai/usage", { params: { query: { period } } })),
    staleTime: 30_000,
  });

/** Uji koneksi tidak mengubah data tersimpan, kecuali waktu uji terakhir. */
export function useTestAiConnection() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: AiTestRequest) => unwrap(await api.POST("/admin/ai/test", { body })),
    onSuccess: () => qc.invalidateQueries({ queryKey: aiKeys.config }),
  });
}

function useConfigMutation<V>(run: (variables: V) => Promise<AiConfigResponse>) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: run,
    onSuccess: (data) => {
      qc.setQueryData(aiKeys.config, data);
      // Batas bulanan ikut tampil di tab Pemakaian.
      return qc.invalidateQueries({ queryKey: ["admin", "ai", "usage"] });
    },
  });
}

export function useSaveAiConfig() {
  return useConfigMutation(async (body: SaveAiConfigRequest) =>
    unwrap(await api.PUT("/admin/ai", { body })),
  );
}

export function useEnableAi() {
  return useConfigMutation(async () => unwrap(await api.POST("/admin/ai/enable")));
}

export function useDisableAi() {
  return useConfigMutation(async () => unwrap(await api.POST("/admin/ai/disable")));
}

export function useDeleteAiConfig() {
  return useConfigMutation(async () => unwrap(await api.DELETE("/admin/ai")));
}
