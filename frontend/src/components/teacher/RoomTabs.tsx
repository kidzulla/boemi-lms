import { Link } from "@tanstack/react-router";

import { cn } from "@/lib/utils";

export type RoomTab = "progres" | "nilai";

export interface RoomTabsProps {
  roomId: string;
  current: RoomTab;
  /** `id` panel isi tab (untuk `aria-controls`). */
  panelId?: string;
}

const TAB_BASE =
  "flex h-11 items-center border-b-2 px-4 text-sm font-semibold transition-colors whitespace-nowrap";

/**
 * Tab Progres / Nilai di halaman room aktif & rekap (desain 07, 09). Tiap tab
 * tetap route sendiri (`/guru/room/:id/progres`, `/nilai`) supaya bisa
 * di-bookmark dan di-refresh (docs/DESIGN_SYSTEM.md 8).
 */
export function RoomTabs({ roomId, current, panelId }: RoomTabsProps) {
  const tab = (key: RoomTab, label: string, to: string) => {
    const selected = current === key;
    return (
      <Link
        key={key}
        to={to}
        params={{ id: roomId }}
        role="tab"
        id={`room-tab-${key}`}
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
        {label}
      </Link>
    );
  };
  return (
    <div
      role="tablist"
      aria-label="Data room"
      className="flex gap-1 overflow-x-auto border-b border-border"
      onKeyDown={(e) => {
        if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
        const other = document.getElementById(
          `room-tab-${current === "progres" ? "nilai" : "progres"}`,
        );
        other?.focus();
        other?.click();
      }}
    >
      {tab("progres", "Progres", "/guru/room/$id/progres")}
      {tab("nilai", "Nilai", "/guru/room/$id/nilai")}
    </div>
  );
}
