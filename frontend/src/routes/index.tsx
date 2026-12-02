import { createFileRoute, redirect } from "@tanstack/react-router";

import { homeForRole, meQueryOptions } from "@/lib/auth";

// Halaman utama: ke halaman awal peran bila sudah login, selain itu /login.
export const Route = createFileRoute("/")({
  beforeLoad: async ({ context }) => {
    const me = await context.queryClient.ensureQueryData(meQueryOptions);
    throw redirect({ to: me ? homeForRole(me.role) : "/login", replace: true });
  },
});
