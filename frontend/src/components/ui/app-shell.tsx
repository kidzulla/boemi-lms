import { Link, useNavigate } from "@tanstack/react-router";
import { LogOut, Menu, X } from "lucide-react";
import { useState, type ReactNode } from "react";

import type { MeResponse } from "@/api/client";
import { useLogout } from "@/lib/auth/hooks";
import { useBranding } from "@/lib/branding/BrandingProvider";
import { cn } from "@/lib/utils";
import { Button } from "./button";
import { ADMIN_NAV, type NavGroup } from "./app-shell-nav";
import { SchoolLogo } from "./school-logo";

const ITEM_BASE =
  "flex h-10 items-center gap-3 rounded-md px-3 text-sm font-medium transition-colors";
const ITEM_INACTIVE = "text-text hover:bg-surface-muted";
const ITEM_ACTIVE = "bg-primary-50 text-primary-700";

export interface AppShellProps {
  me: MeResponse;
  /** Grup menu sidebar per peran. */
  nav: NavGroup[];
  /** Label peran di bawah nama sekolah, mis. "Super admin". */
  roleLabel: string;
  /** `aria-label` elemen `nav`. */
  navLabel: string;
  /** Awalan id untuk menu HP (unik per shell). */
  idPrefix?: string;
  children: ReactNode;
}

/**
 * Kerangka halaman per peran (docs/DESIGN_SYSTEM.md 5 `AppShell`): sidebar
 * kiri di layar md+, menu lipat di atas konten pada HP. Logo, nama sekolah,
 * dan versi dari branding; nama pengguna dari `me`.
 */
export function AppShell({
  me,
  nav,
  roleLabel,
  navLabel,
  idPrefix = "app",
  children,
}: AppShellProps) {
  const branding = useBranding();
  const navigate = useNavigate();
  const logout = useLogout();
  const [open, setOpen] = useState(false);
  const schoolName = branding.name || me.school.name;
  const mobileNavId = `${idPrefix}-mobile-nav`;

  const doLogout = () =>
    logout.mutate(undefined, {
      onSettled: () => void navigate({ to: "/login", replace: true }),
    });

  const navList = (
    <nav aria-label={navLabel} className="flex flex-col gap-4">
      {nav.map((group, gi) => (
        <div key={group.label ?? gi} className="flex flex-col gap-1">
          {group.label ? (
            <p className="px-3 text-xs font-semibold uppercase tracking-wide text-text-muted">
              {group.label}
            </p>
          ) : null}
          {group.items.map((item) => {
            const ItemIcon = item.icon;
            if (item.disabledTitle) {
              return (
                <span
                  key={item.to}
                  aria-disabled="true"
                  title={item.disabledTitle}
                  className={cn(ITEM_BASE, "cursor-not-allowed text-text-muted opacity-60")}
                >
                  <ItemIcon className="size-4 shrink-0" aria-hidden="true" />
                  {item.label}
                </span>
              );
            }
            return (
              <Link
                key={item.to}
                to={item.to}
                activeOptions={{ exact: item.exact ?? false }}
                className={ITEM_BASE}
                activeProps={{ className: ITEM_ACTIVE, "aria-current": "page" }}
                inactiveProps={{ className: ITEM_INACTIVE }}
                onClick={() => setOpen(false)}
              >
                <ItemIcon className="size-4 shrink-0" aria-hidden="true" />
                {item.label}
              </Link>
            );
          })}
        </div>
      ))}
    </nav>
  );

  const identity = (
    <div className="flex min-w-0 items-center gap-3">
      <SchoolLogo name={schoolName} logoUrl={branding.logo_url} size="md" />
      <div className="min-w-0">
        <p className="truncate text-sm font-semibold text-text" title={schoolName}>
          {schoolName}
        </p>
        <p className="text-xs text-text-muted">{roleLabel}</p>
      </div>
    </div>
  );

  const footer = (
    <div className="flex flex-col gap-3 border-t border-border pt-4">
      <div className="min-w-0">
        <p className="truncate text-sm font-medium text-text" title={me.full_name}>
          {me.full_name}
        </p>
        <p className="truncate font-mono text-xs text-text-muted">{me.username}</p>
      </div>
      <Button
        type="button"
        variant="secondary"
        size="sm"
        loading={logout.isPending}
        onClick={doLogout}
        className="justify-start"
      >
        <LogOut aria-hidden="true" />
        Keluar
      </Button>
      <p className="text-xs text-text-muted">
        Didukung Boemi LMS{branding.app_version ? ` v${branding.app_version}` : ""}
      </p>
    </div>
  );

  return (
    <div className="flex min-h-dvh flex-col md:flex-row">
      {/* Bar atas (HP) */}
      <header className="flex items-center justify-between gap-3 border-b border-border bg-surface px-4 py-3 md:hidden">
        {identity}
        <button
          type="button"
          aria-label={open ? "Tutup menu" : "Buka menu"}
          aria-expanded={open}
          aria-controls={mobileNavId}
          onClick={() => setOpen((v) => !v)}
          className="flex size-10 shrink-0 items-center justify-center rounded-md text-text hover:bg-surface-muted"
        >
          {open ? (
            <X className="size-5" aria-hidden="true" />
          ) : (
            <Menu className="size-5" aria-hidden="true" />
          )}
        </button>
      </header>
      {open ? (
        <div
          id={mobileNavId}
          className="flex flex-col gap-4 border-b border-border bg-surface p-4 md:hidden"
        >
          {navList}
          {footer}
        </div>
      ) : null}

      {/* Sidebar (desktop) */}
      <aside className="sticky top-0 hidden h-dvh w-(--container-sidebar) shrink-0 flex-col gap-6 overflow-y-auto border-r border-border bg-surface p-4 md:flex">
        {identity}
        <div className="flex-1">{navList}</div>
        {footer}
      </aside>

      <main className="min-w-0 flex-1">
        <div className="mx-auto flex w-full max-w-(--container-admin) flex-col gap-6 p-4 md:p-8">
          {children}
        </div>
      </main>
    </div>
  );
}

export interface RoleShellProps {
  me: MeResponse;
  children: ReactNode;
}

/** Kerangka halaman super admin. */
export function AdminShell({ me, children }: RoleShellProps) {
  return (
    <AppShell
      me={me}
      nav={ADMIN_NAV}
      roleLabel="Super admin"
      navLabel="Menu super admin"
      idPrefix="admin"
    >
      {children}
    </AppShell>
  );
}
