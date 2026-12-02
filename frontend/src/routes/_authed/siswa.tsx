import { Outlet, createFileRoute, redirect } from "@tanstack/react-router";

import { ToastProvider, Toaster } from "@/components/ui/toast";
import { homeForRole } from "@/lib/auth";

/**
 * Layout area siswa: hanya guard peran + toast. Shell dipasang per halaman,
 * karena `/siswa/ujian/:code/kerjakan` harus tanpa menu (docs/TRD.md 17).
 */
export const Route = createFileRoute("/_authed/siswa")({
  beforeLoad: ({ context }) => {
    if (context.me.role !== "student") {
      throw redirect({ to: homeForRole(context.me.role), replace: true });
    }
  },
  component: () => (
    <ToastProvider>
      <Outlet />
      <Toaster />
    </ToastProvider>
  ),
});
