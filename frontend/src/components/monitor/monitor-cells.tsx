import type { MonitorParticipant } from "@/api/client";
import { StatusBadge } from "@/components/ui/status-badge";
import {
  DISPLAY_STATUS_LABEL,
  MONITOR_SUBMIT_REASON_LABEL,
  displayStatus,
  formatClock,
  formatCountdown,
  remainingSeconds,
  violationLabel,
} from "@/lib/monitor";
import { cn } from "@/lib/utils";

/** Nama/judul lebih panjang dari ini diberi tooltip (DESIGN_SYSTEM 5, MonitorRoomList). */
export const TOOLTIP_AFTER_CHARS = 28;

/**
 * Teks dipotong (1 atau 2 baris) yang bisa dibaca utuh saat disorot (FR-56).
 * Tooltip bawaan browser (`title`), supaya CSS halaman ujian tetap di bawah
 * anggaran 150 KB (docs/TRD.md 8); bisa difokus keyboard bila terpotong.
 */
export function TruncatedText({
  text,
  lines = 1,
  className,
}: {
  text: string;
  lines?: 1 | 2;
  className?: string;
}) {
  const long = text.length > TOOLTIP_AFTER_CHARS;
  return (
    <span
      title={long ? text : undefined}
      tabIndex={long ? 0 : undefined}
      className={cn("block", lines === 1 ? "truncate" : "line-clamp-2", className)}
    >
      {text}
    </span>
  );
}

export function MonitorStatusBadge({
  participant,
}: {
  participant: Pick<MonitorParticipant, "status" | "needs_attention" | "last_chance">;
}) {
  const s = displayStatus(participant);
  return <StatusBadge kind={s}>{DISPLAY_STATUS_LABEL[s]}</StatusBadge>;
}

/**
 * Kolom Waktu: sisa waktu dari jam server untuk yang sedang mengerjakan
 * (warning < 5 menit), jam kirim + cara kirim, atau "–".
 */
export function MonitorTimeCell({
  participant: p,
  serverNow,
  elapsedMs,
}: {
  participant: MonitorParticipant;
  serverNow: string;
  elapsedMs: number;
}) {
  if (p.status === "in_progress") {
    const left = remainingSeconds(p.deadline_at, serverNow, elapsedMs) ?? 0;
    return (
      <span
        className={cn(
          "font-mono font-medium tabular-nums",
          left < 300 ? "text-warning-600" : "text-text",
        )}
      >
        Sisa {formatCountdown(left)}
      </span>
    );
  }
  if (p.status === "submitted") {
    return (
      <span className="flex flex-col gap-0.5">
        <span>Dikirim {formatClock(p.submitted_at)}</span>
        {p.submit_reason ? (
          <span className="text-xs text-text-muted">
            {MONITOR_SUBMIT_REASON_LABEL[p.submit_reason]}
          </span>
        ) : null}
      </span>
    );
  }
  return (
    <span className="flex flex-col gap-0.5">
      <span className="text-text-muted">–</span>
      <span className="text-xs text-text-muted">
        {p.status === "not_taken" ? "Room ditutup sebelum mulai" : "Belum klik Mulai"}
      </span>
    </span>
  );
}

/**
 * Pelanggaran terhadap batas room ("3 dari 4", S15): warning bila ada
 * pelanggaran aktif, danger bila tinggal satu atau sudah mencapai batas;
 * lalu jenis & jam kejadian, jumlah amnesti, dan catatan tutup halaman.
 */
export function MonitorViolationCell({
  participant: p,
  align = "end",
  prefix,
}: {
  participant: MonitorParticipant;
  align?: "start" | "end";
  /** Teks sebelum angka di kartu HP: "Pelanggaran". */
  prefix?: string;
}) {
  const active = p.active_violation_count;
  const limit = p.max_focus_violations;
  const started = p.status === "in_progress" || p.status === "submitted";
  const high = active >= limit || p.last_chance;
  const last = violationLabel(p);
  return (
    <span
      className={cn(
        "flex flex-col gap-0.5",
        align === "end" ? "items-end text-right" : "items-start",
      )}
    >
      <span className={cn(prefix && "text-text-muted")}>
        {prefix ? `${prefix} ` : null}
        <span
          className={cn(
            "tabular-nums",
            high
              ? "font-bold text-danger-600"
              : active >= 1
                ? "font-bold text-warning-600"
                : prefix
                  ? "font-bold text-text"
                  : "text-text-muted",
          )}
        >
          {started ? `${active} dari ${limit}` : "–"}
        </span>
      </span>
      {last ? <span className="text-xs text-text-muted">{last}</span> : null}
      {p.amnesty_count > 0 ? (
        <span className="text-xs text-text-muted">
          Amnesti ×{p.amnesty_count} · total {p.violation_count}
        </span>
      ) : null}
      {p.page_closed_count > 0 ? (
        <span className="text-xs text-text-muted">Tutup halaman ×{p.page_closed_count}</span>
      ) : null}
    </span>
  );
}
