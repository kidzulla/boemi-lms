import { Outlet, createFileRoute, redirect } from "@tanstack/react-router";

import { TeacherShell } from "@/components/teacher/TeacherShell";
import { ToastProvider, Toaster } from "@/components/ui/toast";
import { homeForRole } from "@/lib/auth";

/** Layout area guru: guard peran + `TeacherShell` + toast. */
export const Route = createFileRoute("/_authed/guru")({
  beforeLoad: ({ context }) => {
    if (context.me.role !== "teacher") {
      throw redirect({ to: homeForRole(context.me.role), replace: true });
    }
  },
  component: TeacherLayout,
});

function TeacherLayout() {
  const { me } = Route.useRouteContext();
  return (
    <ToastProvider>
      <TeacherShell me={me}>
        <Outlet />
      </TeacherShell>
      <Toaster />
    </ToastProvider>
  );
}
