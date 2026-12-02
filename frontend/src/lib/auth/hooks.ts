import { useMutation, useQueryClient, useSuspenseQuery } from "@tanstack/react-query";

import { ApiError, api, type MeResponse, type SetupRequest } from "@/api/client";
import { meQueryOptions, setupStatusQueryOptions } from "./queries";

export function useMe(): MeResponse | null {
  return useSuspenseQuery(meQueryOptions).data;
}

export function useLogin() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (body: { username: string; password: string }) => {
      const { data, error, response } = await api.POST("/auth/login", { body });
      const status = response.status;
      if (error || !data) throw new ApiError(status, error);
      return data;
    },
    onSuccess: (me) => {
      queryClient.setQueryData(meQueryOptions.queryKey, me);
    },
  });
}

export function useLogout() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async () => {
      const { error, response } = await api.POST("/auth/logout");
      const status = response.status;
      if (error) throw new ApiError(status, error);
    },
    onSettled: () => {
      queryClient.setQueryData(meQueryOptions.queryKey, null);
    },
  });
}

export function useSetup() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (body: SetupRequest) => {
      const { data, error, response } = await api.POST("/setup", { body });
      const status = response.status;
      if (error || !data) throw new ApiError(status, error);
      return data;
    },
    onSuccess: () => {
      queryClient.setQueryData(setupStatusQueryOptions.queryKey, true);
      void queryClient.invalidateQueries({ queryKey: ["branding"] });
    },
  });
}
