import { createFileRoute, redirect } from "@tanstack/react-router";

import { LoginPage } from "@/components/LoginPage";
import { afterLoginTarget, meQueryOptions } from "@/lib/auth";

export const Route = createFileRoute("/login")({
  validateSearch: (search: Record<string, unknown>): { next?: string } => ({
    next: typeof search.next === "string" && search.next !== "" ? search.next : undefined,
  }),
  // Sudah login → langsung ke halaman awal peran (atau ?next=).
  beforeLoad: async ({ context, search }) => {
    const me = await context.queryClient.ensureQueryData(meQueryOptions);
    if (me) throw redirect({ to: afterLoginTarget(me.role, search.next), replace: true });
  },
  component: LoginRoute,
});

function LoginRoute() {
  const { next } = Route.useSearch();
  return <LoginPage next={next} />;
}
