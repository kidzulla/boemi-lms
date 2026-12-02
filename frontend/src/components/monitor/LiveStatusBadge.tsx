import { RefreshCw, Wifi, WifiOff } from "lucide-react";

import { cn } from "@/lib/utils";

/**
 * Status koneksi dashboard (FR-60): `live` = stream SSE tersambung (S13),
 * `reconnecting` = stream sedang dibuka/disambung ulang atau polling gagal,
 * `polling` = cadangan snapshot tiap 10 detik setelah SSE gagal 3 kali
 * (`liveStatusOf` di `lib/monitor/stream.ts`).
 */
export type LiveStatus = "live" | "reconnecting" | "polling";

const META: Record<LiveStatus, { label: string; className: string; icon: typeof Wifi }> = {
  live: { label: "Langsung", className: "bg-success-50 text-success-600", icon: Wifi },
  reconnecting: {
    label: "Menyambung ulang…",
    className: "bg-warning-50 text-warning-600",
    icon: WifiOff,
  },
  polling: {
    label: "Diperbarui tiap 10 detik",
    className: "bg-neutral-100 text-neutral-700",
    icon: RefreshCw,
  },
};

export function LiveStatusBadge({ status }: { status: LiveStatus }) {
  const meta = META[status];
  const Icon = meta.icon;
  return (
    <span
      role="status"
      className={cn(
        "inline-flex items-center gap-1 whitespace-nowrap rounded-sm px-2 py-0.5 text-xs font-medium",
        meta.className,
      )}
    >
      <Icon className="size-3.5 shrink-0" aria-hidden="true" />
      {meta.label}
    </span>
  );
}
