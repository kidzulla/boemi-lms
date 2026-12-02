import { Link } from "@tanstack/react-router";

import { cn } from "@/lib/utils";

export type AiTab = "konfigurasi" | "pemakaian";

export interface AiTabsProps {
  current: AiTab;
  /** `id` panel isi tab (untuk `aria-controls`). */
  panelId?: string;
}

const TAB_BASE =
  "flex h-11 items-center border-b-2 px-4 text-sm font-semibold transition-colors whitespace-nowrap";

const TABS: { key: AiTab; label: string; to: string }[] = [
  { key: "konfigurasi", label: "Konfigurasi", to: "/admin/asisten-ai" },
  { key: "pemakaian", label: "Pemakaian", to: "/admin/asisten-ai/pemakaian" },
];

/**
 * Tab Konfigurasi / Pemakaian di halaman Asisten AI (docs/DESIGN_SYSTEM.md
 * 5.4). Pola `RoomTabs`: tiap tab route sendiri supaya bisa di-bookmark dan
 * di-refresh; panah kiri/kanan berpindah tab.
 */
export function AiTabs({ current, panelId }: AiTabsProps) {
  return (
    <div
      role="tablist"
      aria-label="Asisten AI"
      className="flex gap-1 overflow-x-auto border-b border-border"
      onKeyDown={(e) => {
        if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
        const other = TABS.find((tab) => tab.key !== current);
        const el = other ? document.getElementById(`ai-tab-${other.key}`) : null;
        el?.focus();
        el?.click();
      }}
    >
      {TABS.map((tab) => {
        const selected = tab.key === current;
        return (
          <Link
            key={tab.key}
            to={tab.to}
            role="tab"
            id={`ai-tab-${tab.key}`}
            aria-selected={selected}
            aria-controls={selected ? panelId : undefined}
            tabIndex={selected ? 0 : -1}
            className={cn(
              TAB_BASE,
              selected
                ? "border-primary-600 text-primary-700"
                : "border-transparent text-text-muted hover:border-border hover:text-text",
            )}
          >
            {tab.label}
          </Link>
        );
      })}
    </div>
  );
}
