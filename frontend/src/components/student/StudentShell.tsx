import { Link, useNavigate } from "@tanstack/react-router";
import { ChevronLeft } from "lucide-react";
import type { ReactNode } from "react";

import type { MeResponse } from "@/api/client";
import { Button } from "@/components/ui/button";
import { SchoolLogo } from "@/components/ui/school-logo";
import { useLogout } from "@/lib/auth/hooks";
import { useBranding } from "@/lib/branding/BrandingProvider";
import { cn } from "@/lib/utils";

/** Tautan kembali di halaman turunan beranda (Info ujian, Detail hasil). */
export interface StudentBackLink {
  /** Teks tombol, mis. "Kembali" atau "Riwayat Ujian". */
  label: string;
}

export interface StudentTopBarProps {
  schoolName: string;
  logoUrl?: string | null;
  fullName: string;
  /** HP: tombol kembali menggantikan logo + Keluar (desain Info ujian, Detail hasil). */
  back?: StudentBackLink;
  /** Tanpa tombol Keluar (desain Info ujian). */
  hideLogout?: boolean;
  onLogout: () => void;
  loggingOut?: boolean;
}

const backClass = "self-start px-3 text-primary-700";

function BackLink({ label, className }: StudentBackLink & { className?: string }) {
  return (
    <Button asChild variant="ghost" className={cn(backClass, className)}>
      <Link to="/siswa">
        <ChevronLeft aria-hidden="true" />
        {label}
      </Link>
    </Button>
  );
}

/**
 * Bar atas area siswa (desain "Layar Murid"): logo/inisial bulat + nama
 * sekolah, nama siswa (desktop), Keluar. Di HP halaman turunan memakai
 * tombol kembali + nama sekolah kecil di kanan. Branding dari ADR-10.
 */
export function StudentTopBar({
  schoolName,
  logoUrl,
  fullName,
  back,
  hideLogout = false,
  onLogout,
  loggingOut = false,
}: StudentTopBarProps) {
  return (
    <header className="flex min-h-14 items-center gap-3 border-b border-border bg-surface px-4 py-2 lg:px-8 lg:py-3">
      {back ? (
        <>
          <BackLink {...back} className="-ml-2 lg:hidden" />
          <p className="min-w-0 flex-1 truncate text-right text-sm font-medium text-text-muted lg:hidden">
            {schoolName}
          </p>
        </>
      ) : null}
      <div className={cn("flex min-w-0 flex-1 items-center gap-3", back && "hidden lg:flex")}>
        <SchoolLogo name={schoolName} logoUrl={logoUrl} className="size-9 rounded-full" />
        <p className="min-w-0 flex-1 truncate font-bold text-text" title={schoolName}>
          {schoolName}
        </p>
        <p className="hidden max-w-xs truncate text-sm text-text-muted lg:block">{fullName}</p>
        {hideLogout ? null : (
          <Button
            type="button"
            variant="ghost"
            className="-mr-2 px-3 text-primary-700"
            loading={loggingOut}
            onClick={onLogout}
          >
            Keluar
          </Button>
        )}
      </div>
    </header>
  );
}

export interface StudentShellProps {
  me: MeResponse;
  children: ReactNode;
  back?: StudentBackLink;
  hideLogout?: boolean;
  /** `wide`: beranda (dua kolom di desktop); `narrow`: info ujian & detail hasil. */
  width?: "wide" | "narrow";
}

/**
 * Kerangka halaman siswa (beranda, info ujian, detail hasil); tanpa menu
 * samping/bawah. Halaman `kerjakan` dan `selesai` tidak memakainya.
 */
export function StudentShell({
  me,
  children,
  back,
  hideLogout,
  width = "wide",
}: StudentShellProps) {
  const branding = useBranding();
  const navigate = useNavigate();
  const logout = useLogout();
  return (
    <div className="flex min-h-dvh flex-col bg-surface-muted">
      <StudentTopBar
        schoolName={branding.name || me.school.name}
        logoUrl={branding.logo_url}
        fullName={me.full_name}
        back={back}
        hideLogout={hideLogout}
        loggingOut={logout.isPending}
        onLogout={() =>
          logout.mutate(undefined, {
            onSettled: () => void navigate({ to: "/login", replace: true }),
          })
        }
      />
      <main
        className={cn(
          "mx-auto flex w-full flex-1 flex-col gap-6 px-4 py-6 lg:p-8",
          width === "wide" ? "max-w-7xl" : "max-w-3xl",
        )}
      >
        {back ? <BackLink {...back} className="-mb-2 hidden lg:inline-flex" /> : null}
        {children}
      </main>
    </div>
  );
}
