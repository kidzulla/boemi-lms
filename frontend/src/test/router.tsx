import {
  RouterProvider,
  createMemoryHistory,
  createRootRoute,
  createRouter,
} from "@tanstack/react-router";
import type { ReactNode } from "react";

/**
 * Router memori minimal untuk tes/story komponen yang memakai `Link`:
 * elemen dirender sebagai route akar, jadi href tetap terbentuk tanpa
 * routeTree aplikasi.
 */
export function RouterStub({ children, path = "/" }: { children: ReactNode; path?: string }) {
  const rootRoute = createRootRoute({ component: () => children });
  const router = createRouter({
    routeTree: rootRoute,
    history: createMemoryHistory({ initialEntries: [path] }),
  });
  return <RouterProvider router={router} />;
}
