import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
  Outlet,
  RouterProvider,
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
} from "@tanstack/react-router";
import type { ReactNode } from "react";

import { ToastProvider, Toaster } from "@/components/ui/toast";
import { BrandingProvider } from "@/lib/branding/BrandingProvider";
import { neutralBranding } from "@/lib/branding/branding";
import { teacherKeys } from "@/lib/teacher";
import { storyAssignments, storyTeacher } from "./story-fixtures";
import { TeacherShell } from "./TeacherShell";

export interface TeacherStoryFrameProps {
  children: ReactNode;
  /** Path awal router memori, menentukan menu yang aktif. */
  path?: string;
  /** Bungkus dengan `TeacherShell` (bar atas + menu). */
  shell?: boolean;
  /** Data awal cache TanStack Query: `[queryKey, data]`. */
  seed?: [readonly unknown[], unknown][];
}

/**
 * Bingkai story area guru: QueryClient (cache diisi, tanpa jaringan), branding
 * contoh, toast, dan router memori yang menerima path apa pun.
 */
export function TeacherStoryFrame({
  children,
  path = "/guru/room",
  shell = true,
  seed = [],
}: TeacherStoryFrameProps) {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, staleTime: Infinity, enabled: false } },
  });
  client.setQueryData(teacherKeys.assignments, { items: storyAssignments });
  for (const [key, data] of seed) client.setQueryData(key, data);
  const rootRoute = createRootRoute({
    component: () =>
      shell ? (
        <TeacherShell me={storyTeacher}>
          <Outlet />
        </TeacherShell>
      ) : (
        <Outlet />
      ),
  });
  const page = createRoute({
    getParentRoute: () => rootRoute,
    path: "$",
    component: () => children,
  });
  const router = createRouter({
    routeTree: rootRoute.addChildren([page]),
    history: createMemoryHistory({ initialEntries: [path] }),
  });
  return (
    <QueryClientProvider client={client}>
      <BrandingProvider value={{ ...neutralBranding, name: "SMP Nusantara Bandung" }}>
        <ToastProvider>
          <RouterProvider router={router} />
          <Toaster />
        </ToastProvider>
      </BrandingProvider>
    </QueryClientProvider>
  );
}
