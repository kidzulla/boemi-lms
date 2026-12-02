import { createFileRoute, redirect, useNavigate } from "@tanstack/react-router";
import { useCallback } from "react";

import { AlertSoundToggle } from "@/components/monitor/AlertSoundToggle";
import { MonitorDashboard } from "@/components/monitor/MonitorDashboard";
import { ProctorTopBar } from "@/components/monitor/ProctorTopBar";
import { ToastProvider, Toaster } from "@/components/ui/toast";
import { homeForRole, useLogout } from "@/lib/auth";
import { useBranding, usePageTitle } from "@/lib/branding/BrandingProvider";
import { useAlertSound } from "@/lib/monitor";
import { isRoomCodeShape, normalizeRoomCode } from "@/lib/student/room-code";

interface ProctorSearch {
  /** `/pengawas?room=KODE` langsung menambah room ini (docs/TRD.md 17). */
  room?: string;
}

/**
 * Dashboard pengawas (S11, ADR-15): `ProctorTopBar` + `MonitorDashboard`.
 * Halaman awal pengawas setelah login; peran lain diarahkan ke halamannya.
 */
export const Route = createFileRoute("/_authed/pengawas")({
  validateSearch: (search: Record<string, unknown>): ProctorSearch => {
    const room = typeof search.room === "string" ? normalizeRoomCode(search.room) : "";
    return { room: isRoomCodeShape(room) ? room : undefined };
  },
  beforeLoad: ({ context }) => {
    if (context.me.role !== "proctor") {
      throw redirect({ to: homeForRole(context.me.role), replace: true });
    }
  },
  component: ProctorHome,
});

function ProctorHome() {
  usePageTitle("Pengawasan ujian");
  const { me } = Route.useRouteContext();
  const { room } = Route.useSearch();
  const branding = useBranding();
  const navigate = useNavigate();
  const logout = useLogout();
  const sound = useAlertSound();
  const clearRoomParam = useCallback(
    () => void navigate({ to: "/pengawas", search: {}, replace: true }),
    [navigate],
  );

  return (
    <ToastProvider>
      <div className="flex min-h-dvh flex-col bg-surface-muted">
        <ProctorTopBar
          schoolName={branding.name || me.school.name}
          logoUrl={branding.logo_url}
          fullName={me.full_name}
          loggingOut={logout.isPending}
          onLogout={() =>
            logout.mutate(undefined, {
              onSettled: () => void navigate({ to: "/login", replace: true }),
            })
          }
          mobileActions={
            <AlertSoundToggle on={sound.enabled} onToggle={sound.toggle} variant="icon" />
          }
        />
        <main className="mx-auto flex w-full max-w-(--container-admin) flex-1 flex-col p-4 md:p-8">
          <MonitorDashboard
            userId={me.id}
            heading="Pengawasan ujian"
            sound={sound}
            soundInTopBar
            initialCode={room}
            onInitialCodeHandled={clearRoomParam}
          />
        </main>
        <p className="pb-6 text-center text-xs text-text-muted">
          Didukung Boemi LMS{branding.app_version ? ` v${branding.app_version}` : ""}
        </p>
      </div>
      <Toaster />
    </ToastProvider>
  );
}
