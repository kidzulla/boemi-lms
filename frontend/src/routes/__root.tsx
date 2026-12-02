import type { QueryClient } from "@tanstack/react-query";
import { Outlet, createRootRouteWithContext, redirect } from "@tanstack/react-router";

import { NETWORK_ERROR_MESSAGE } from "@/api/client";
import { setupStatusQueryOptions } from "@/lib/auth";

export interface RouterContext {
  queryClient: QueryClient;
}

/** Halaman yang boleh dibuka tanpa memandang status setup. */
const SETUP_EXEMPT = new Set(["/akun-nonaktif"]);

export const Route = createRootRouteWithContext<RouterContext>()({
  // ADR-08: selama school_profile kosong, semua route diarahkan ke /setup;
  // setelah selesai, /setup diarahkan ke /login.
  beforeLoad: async ({ context, location }) => {
    const setupDone = await context.queryClient.ensureQueryData(setupStatusQueryOptions);
    const onSetup = location.pathname === "/setup";
    if (!setupDone && !onSetup && !SETUP_EXEMPT.has(location.pathname)) {
      throw redirect({ to: "/setup" });
    }
    if (setupDone && onSetup) {
      throw redirect({ to: "/login" });
    }
  },
  component: () => <Outlet />,
  errorComponent: () => (
    <main className="flex min-h-dvh items-center justify-center p-4">
      <p role="alert" className="text-text-muted">
        {NETWORK_ERROR_MESSAGE}
      </p>
    </main>
  ),
  notFoundComponent: () => (
    <main className="flex min-h-dvh items-center justify-center p-4">
      <p className="text-text-muted">Halaman tidak ditemukan</p>
    </main>
  ),
});
