import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate, useRouterState } from "@tanstack/react-router";
import { Eye, List, LogOut, Plus } from "lucide-react";
import type { ReactNode } from "react";

import type { MeResponse } from "@/api/client";
import { Button } from "@/components/ui/button";
import { SchoolLogo } from "@/components/ui/school-logo";
import { useLogout } from "@/lib/auth/hooks";
import { useBranding } from "@/lib/branding/BrandingProvider";
import { assignmentsQueryOptions, personInitials } from "@/lib/teacher";
import { cn } from "@/lib/utils";

export interface TeacherTopBarProps {
  schoolName: string;
  logoUrl?: string | null;
  fullName: string;
  /** Mapel yang diampu (`GET /teacher/assignments`); `undefined` saat memuat. */
  subjects?: string[];
  onLogout: () => void;
  loggingOut?: boolean;
}

/** "Guru IPA · Informatika"; "Guru" saja bila belum ada mapel atau masih memuat. */
// eslint-disable-next-line react-refresh/only-export-components
export function teacherSubtitle(subjects: string[] | undefined): string {
  return subjects && subjects.length > 0 ? `Guru ${subjects.join(" · ")}` : "Guru";
}

/**
 * Bar atas area guru (desain 02–09): logo/inisial + nama sekolah + "Kuis &
 * Ujian" di kiri; nama guru, mapel yang diampu, avatar inisial, dan Keluar
 * (desktop) di kanan. Nama, logo, dan warna sekolah dari branding (ADR-10).
 */
export function TeacherTopBar({
  schoolName,
  logoUrl,
  fullName,
  subjects,
  onLogout,
  loggingOut = false,
}: TeacherTopBarProps) {
  const subtitle = teacherSubtitle(subjects);
  return (
    <header className="sticky top-0 z-30 flex h-16 items-center justify-between gap-3 border-b border-border bg-surface px-4 md:px-6">
      <div className="flex min-w-0 items-center gap-3">
        <SchoolLogo name={schoolName} logoUrl={logoUrl} size="sm" />
        <p className="truncate text-sm font-semibold text-text" title={schoolName}>
          {schoolName}
        </p>
        <span className="hidden shrink-0 border-l border-border pl-3 text-sm text-text-muted sm:inline">
          Kuis &amp; Ujian
        </span>
      </div>
      <div className="flex shrink-0 items-center gap-3">
        <div className="hidden min-w-0 flex-col items-end text-right sm:flex">
          <p className="max-w-56 truncate text-sm font-semibold text-text" title={fullName}>
            {fullName}
          </p>
          <p className="max-w-56 truncate text-xs text-text-muted" title={subtitle}>
            {subtitle}
          </p>
        </div>
        <span
          aria-hidden="true"
          className="flex size-9 shrink-0 items-center justify-center rounded-full bg-primary-50 text-xs font-semibold text-primary-700"
        >
          {personInitials(fullName)}
        </span>
        <span className="sr-only sm:hidden">
          {fullName}, {subtitle}
        </span>
        <Button
          type="button"
          variant="ghost"
          className="hidden md:inline-flex"
          loading={loggingOut}
          onClick={onLogout}
        >
          <LogOut aria-hidden="true" />
          Keluar
        </Button>
      </div>
    </header>
  );
}

type NavKey = "list" | "new" | "monitor";

/**
 * Daftar Room aktif di semua halaman room kecuali Buat Room (desain 04–09);
 * "Mode pengawas" di `/guru/pengawas` (S12, desain G1–G5).
 */
// eslint-disable-next-line react-refresh/only-export-components
export function activeTeacherNav(pathname: string): NavKey | null {
  if (pathname.startsWith("/guru/pengawas")) return "monitor";
  if (pathname.startsWith("/guru/room/baru")) return "new";
  if (pathname.startsWith("/guru/room")) return "list";
  return null;
}

const SIDE_ITEM =
  "flex h-10 items-center gap-3 rounded-md px-3 text-sm font-medium transition-colors";

export interface TeacherShellProps {
  me: MeResponse;
  children: ReactNode;
}

/**
 * Kerangka area guru (desain 02–09, G1–G5): bar atas, menu samping "Daftar
 * Room" / "Buat Room" / "Mode pengawas" di layar md+, menu bawah "Room" /
 * "Buat Room" / "Pengawas" / "Keluar" di HP.
 */
export function TeacherShell({ me, children }: TeacherShellProps) {
  const branding = useBranding();
  const navigate = useNavigate();
  const logout = useLogout();
  const assignments = useQuery(assignmentsQueryOptions);
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const active = activeTeacherNav(pathname);
  const schoolName = branding.name || me.school.name;

  const doLogout = () =>
    logout.mutate(undefined, {
      onSettled: () => void navigate({ to: "/login", replace: true }),
    });

  const sideLink = (key: NavKey, to: string, label: string, icon: ReactNode) => (
    <Link
      to={to}
      aria-current={active === key ? "page" : undefined}
      className={cn(
        SIDE_ITEM,
        active === key ? "bg-primary-50 text-primary-700" : "text-text hover:bg-surface-muted",
      )}
    >
      {icon}
      {label}
    </Link>
  );

  const bottomItem =
    "flex min-h-14 flex-1 flex-col items-center justify-center gap-1 text-xs font-medium";

  return (
    <div className="flex min-h-dvh flex-col">
      <TeacherTopBar
        schoolName={schoolName}
        logoUrl={branding.logo_url}
        fullName={me.full_name}
        subjects={assignments.data?.items.map((a) => a.subject.name)}
        onLogout={doLogout}
        loggingOut={logout.isPending}
      />
      <div className="flex flex-1">
        <nav
          aria-label="Menu guru"
          className="sticky top-16 hidden h-[calc(100dvh-4rem)] w-56 shrink-0 flex-col gap-1 border-r border-border bg-surface p-3 md:flex"
        >
          {sideLink(
            "list",
            "/guru/room",
            "Daftar Room",
            <List className="size-4" aria-hidden="true" />,
          )}
          {sideLink(
            "new",
            "/guru/room/baru",
            "Buat Room",
            <Plus className="size-4" aria-hidden="true" />,
          )}
          {sideLink(
            "monitor",
            "/guru/pengawas",
            "Mode pengawas",
            <Eye className="size-4" aria-hidden="true" />,
          )}
        </nav>
        <main className="min-w-0 flex-1 pb-20 md:pb-0">
          <div className="mx-auto flex w-full max-w-(--container-admin) flex-col gap-6 p-4 md:p-8">
            {children}
          </div>
        </main>
      </div>
      <nav
        aria-label="Menu guru"
        className="fixed inset-x-0 bottom-0 z-30 flex border-t border-border bg-surface md:hidden"
      >
        <Link
          to="/guru/room"
          aria-current={active === "list" ? "page" : undefined}
          className={cn(bottomItem, active === "list" ? "text-primary-700" : "text-text-muted")}
        >
          <List className="size-5" aria-hidden="true" />
          Room
        </Link>
        <Link
          to="/guru/room/baru"
          aria-current={active === "new" ? "page" : undefined}
          className={cn(bottomItem, active === "new" ? "text-primary-700" : "text-text-muted")}
        >
          <Plus className="size-5" aria-hidden="true" />
          Buat Room
        </Link>
        <Link
          to="/guru/pengawas"
          aria-current={active === "monitor" ? "page" : undefined}
          className={cn(bottomItem, active === "monitor" ? "text-primary-700" : "text-text-muted")}
        >
          <Eye className="size-5" aria-hidden="true" />
          Pengawas
        </Link>
        <button
          type="button"
          onClick={doLogout}
          disabled={logout.isPending}
          className={cn(bottomItem, "text-text-muted disabled:opacity-60")}
        >
          <LogOut className="size-5" aria-hidden="true" />
          Keluar
        </button>
      </nav>
    </div>
  );
}
