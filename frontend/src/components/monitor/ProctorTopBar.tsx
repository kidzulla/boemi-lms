import { LogOut } from "lucide-react";
import type { ReactNode } from "react";

import { Button } from "@/components/ui/button";
import { SchoolLogo } from "@/components/ui/school-logo";
import { personInitials } from "@/lib/teacher";

export interface ProctorTopBarProps {
  schoolName: string;
  logoUrl?: string | null;
  fullName: string;
  onLogout: () => void;
  loggingOut?: boolean;
  /** Tombol ikon bunyi untuk HP (`AlertSoundToggle variant="icon"`). */
  mobileActions?: ReactNode;
}

/**
 * Bar atas `/pengawas` (pola `TeacherTopBar`): logo/inisial + nama sekolah +
 * "Mode pengawas" di kiri; nama, "Pengawas", avatar, dan Keluar di kanan.
 * HP: subjudul "Mode pengawas · {nama}", tombol ikon bunyi + Keluar.
 */
export function ProctorTopBar({
  schoolName,
  logoUrl,
  fullName,
  onLogout,
  loggingOut = false,
  mobileActions,
}: ProctorTopBarProps) {
  return (
    <header className="sticky top-0 z-30 flex h-16 items-center justify-between gap-3 border-b border-border bg-surface px-4 md:px-6">
      <div className="flex min-w-0 items-center gap-3">
        <SchoolLogo name={schoolName} logoUrl={logoUrl} size="sm" />
        <div className="flex min-w-0 flex-col md:flex-row">
          <p className="truncate text-sm font-semibold text-text" title={schoolName}>
            {schoolName}
          </p>
          <span className="ml-3 hidden shrink-0 border-l border-border pl-3 text-sm text-text-muted md:inline">
            Mode pengawas
          </span>
          <span className="truncate text-xs text-text-muted md:hidden">
            Mode pengawas · {fullName}
          </span>
        </div>
      </div>
      <div className="flex shrink-0 items-center gap-2">
        <div className="hidden min-w-0 flex-col items-end text-right md:flex">
          <p className="max-w-56 truncate text-sm font-semibold text-text" title={fullName}>
            {fullName}
          </p>
          <p className="text-xs text-text-muted">Pengawas</p>
        </div>
        <span
          aria-hidden="true"
          className="hidden size-9 shrink-0 items-center justify-center rounded-full bg-primary-50 text-xs font-semibold text-primary-700 md:flex"
        >
          {personInitials(fullName)}
        </span>
        <div className="flex items-center md:hidden">{mobileActions}</div>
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
        <button
          type="button"
          aria-label="Keluar"
          onClick={onLogout}
          disabled={loggingOut}
          className="flex size-11 items-center justify-center rounded-md text-text-muted hover:bg-surface-muted disabled:opacity-60 md:hidden"
        >
          <LogOut className="size-5" aria-hidden="true" />
        </button>
      </div>
    </header>
  );
}
