import { queryOptions } from "@tanstack/react-query";

import { ApiError, api, type MeResponse } from "@/api/client";
import { toBranding } from "@/lib/branding/branding";

/** Akun yang sedang login, atau `null` bila tidak ada sesi (401). */
export const meQueryOptions = queryOptions({
  queryKey: ["me"],
  queryFn: async (): Promise<MeResponse | null> => {
    const { data, error, response } = await api.GET("/me");
    const status = response.status;
    if (status === 401) return null;
    if (error || !data) throw new ApiError(status, error);
    return data;
  },
  staleTime: 60_000,
});

/** Apakah wizard /setup sudah selesai (ADR-08). */
export const setupStatusQueryOptions = queryOptions({
  queryKey: ["setup-status"],
  queryFn: async (): Promise<boolean> => {
    const { data, error, response } = await api.GET("/setup/status");
    const status = response.status;
    if (error || !data) throw new ApiError(status, error);
    return data.setup_done;
  },
  staleTime: 5 * 60_000,
});

export const brandingQueryOptions = queryOptions({
  queryKey: ["branding"],
  queryFn: async () => {
    // `no-cache` = selalu revalidasi dengan ETag (murah, 304) supaya perubahan
    // profil sekolah langsung terlihat, bukan setelah max-age 5 menit habis.
    const { data, error, response } = await api.GET("/public/branding", { cache: "no-cache" });
    const status = response.status;
    if (error || !data) throw new ApiError(status, error);
    return toBranding(data);
  },
  staleTime: 5 * 60_000,
});
