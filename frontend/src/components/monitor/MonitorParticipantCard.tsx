import type { MonitorParticipant } from "@/api/client";
import { displayStatus } from "@/lib/monitor";
import { cn } from "@/lib/utils";
import { MonitorStatusBadge, MonitorTimeCell, MonitorViolationCell } from "./monitor-cells";

export interface MonitorParticipantCardProps {
  participant: MonitorParticipant;
  /** Judul ujian room siswa ini. */
  title: string;
  serverNow: string;
  elapsedMs: number;
}

/**
 * Kartu satu siswa di HP (pola kartu `ProgressTable`, FR-56/FR-62): nama,
 * "{Kelas} · {Room ID}", judul ujian, badge status; di bawah waktu dan
 * pelanggaran. Perlu ditegur berlatar `warning-50`.
 */
export function MonitorParticipantCard({
  participant: p,
  title,
  serverNow,
  elapsedMs,
}: MonitorParticipantCardProps) {
  const shown = displayStatus(p);
  const attention = shown === "attention";
  const lastChance = shown === "last_chance";
  return (
    <article
      aria-label={p.full_name}
      className={cn(
        "flex flex-col gap-2 rounded-lg border border-border p-3",
        lastChance ? "bg-danger-50" : attention ? "bg-warning-50" : "bg-surface",
      )}
    >
      <div className="flex items-start justify-between gap-3">
        <div className="flex min-w-0 flex-col">
          <b className="font-semibold text-text">{p.full_name}</b>
          <span className="text-xs text-text-muted">
            {p.class_name ?? "–"} · <span className="font-mono">{p.room_code}</span>
          </span>
          <span className="line-clamp-2 text-xs text-text-muted">{title}</span>
        </div>
        <MonitorStatusBadge participant={p} />
      </div>
      <div className="flex items-start justify-between gap-3 border-t border-border pt-2 text-sm">
        <MonitorTimeCell participant={p} serverNow={serverNow} elapsedMs={elapsedMs} />
        <MonitorViolationCell participant={p} prefix="Pelanggaran" />
      </div>
    </article>
  );
}
