import { Volume2, VolumeX } from "lucide-react";

import { cn } from "@/lib/utils";

export interface AlertSoundToggleProps {
  on: boolean;
  onToggle: () => void;
  /** `icon`: tombol ikon 44 px di bar atas HP. */
  variant?: "button" | "icon";
  className?: string;
}

/**
 * Bunyi peringatan pelanggaran baru (FR-61): "Bunyi menyala" / "Bunyi mati",
 * `aria-pressed`; pilihan diingat di perangkat (docs/DESIGN_SYSTEM.md 5).
 */
export function AlertSoundToggle({
  on,
  onToggle,
  variant = "button",
  className,
}: AlertSoundToggleProps) {
  const Icon = on ? Volume2 : VolumeX;
  if (variant === "icon") {
    return (
      <button
        type="button"
        aria-pressed={on}
        aria-label={on ? "Matikan bunyi peringatan" : "Nyalakan bunyi peringatan"}
        onClick={onToggle}
        className={cn(
          "flex size-11 items-center justify-center rounded-md",
          on ? "bg-primary-50 text-primary-700" : "text-text-muted hover:bg-surface-muted",
          className,
        )}
      >
        <Icon className="size-5" aria-hidden="true" />
      </button>
    );
  }
  return (
    <button
      type="button"
      aria-pressed={on}
      onClick={onToggle}
      className={cn(
        "inline-flex h-10 items-center gap-2 rounded-md border px-4 text-sm font-medium",
        on
          ? "border-primary-600 bg-primary-50 text-primary-700"
          : "border-border bg-surface text-text hover:bg-surface-muted",
        className,
      )}
    >
      <Icon className="size-4" aria-hidden="true" />
      {on ? "Bunyi menyala" : "Bunyi mati"}
    </button>
  );
}
