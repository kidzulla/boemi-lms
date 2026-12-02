import { Outlet, createFileRoute, redirect } from "@tanstack/react-router";

import { meQueryOptions } from "@/lib/auth";

/**
 * Layout tanpa path untuk semua halaman yang butuh login (docs/TRD.md 17:
 * "semua route peran dilindungi guard yang mengecek GET /me").
 */
export const Route = createFileRoute("/_authed")({
  beforeLoad: async ({ context, location }) => {
    const me = await context.queryClient.ensureQueryData(meQueryOptions);
    if (!me) {
      throw redirect({ to: "/login", search: { next: location.href }, replace: true });
    }
    return { me };
  },
  component: () => <Outlet />,
});
