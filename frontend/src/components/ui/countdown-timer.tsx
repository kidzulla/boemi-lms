import { Clock, TimerOff } from "lucide-react";

import { URGENT_THRESHOLD_MS, WARNING_THRESHOLD_MS, formatCountdown } from "@/lib/student/clock";
import { cn } from "@/lib/utils";

export interface CountdownTimerProps {
  /** Sisa waktu menurut jam server (ms); 0 = habis. */
  remainingMs: number;
  className?: string;
}

/**
 * Hitung mundur (docs/DESIGN_SYSTEM.md 5): normal, < 5 menit (warning),
 * < 1 menit (danger), habis. `aria-live="polite"`, berubah `assertive` di
 * bawah 1 menit (bagian 4). Kotak berbingkai dengan angka mono besar.
 */
export function CountdownTimer({ remainingMs, className }: CountdownTimerProps) {
  const over = remainingMs <= 0;
  const urgent = !over && remainingMs < URGENT_THRESHOLD_MS;
  const warning = !over && !urgent && remainingMs < WARNING_THRESHOLD_MS;
  const Icon = over ? TimerOff : Clock;
  return (
    <div
      role="timer"
      aria-live={urgent ? "assertive" : "polite"}
      aria-atomic="true"
      aria-label={over ? "Waktu habis" : `Sisa waktu ${formatCountdown(remainingMs)}`}
      data-state={over ? "over" : urgent ? "urgent" : warning ? "warning" : "normal"}
      className={cn(
        "inline-flex items-center gap-2 rounded-md border px-3 py-2 font-mono text-xl font-semibold tabular-nums",
        (over || urgent) && "border-danger-600 bg-danger-50 text-danger-600",
        warning && "border-warning-600 bg-warning-50 text-warning-600",
        !over && !urgent && !warning && "border-border bg-surface text-text",
        className,
      )}
    >
      <Icon className="size-5 shrink-0" aria-hidden="true" />
      <span className={cn(over && "text-base")}>
        {over ? "Waktu habis" : formatCountdown(remainingMs)}
      </span>
    </div>
  );
}
