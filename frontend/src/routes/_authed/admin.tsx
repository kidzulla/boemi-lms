import { Outlet, createFileRoute, redirect } from "@tanstack/react-router";

import { AdminShell } from "@/components/ui/app-shell";
import { ToastProvider, Toaster } from "@/components/ui/toast";
import { homeForRole } from "@/lib/auth";

/** Layout area super admin: guard peran + `AdminShell` + toast. */
export const Route = createFileRoute("/_authed/admin")({
  beforeLoad: ({ context }) => {
    if (context.me.role !== "super_admin") {
      throw redirect({ to: homeForRole(context.me.role), replace: true });
    }
  },
  component: AdminLayout,
});

function AdminLayout() {
  const { me } = Route.useRouteContext();
  return (
    <ToastProvider>
      <AdminShell me={me}>
        <Outlet />
      </AdminShell>
      <Toaster />
    </ToastProvider>
  );
}
