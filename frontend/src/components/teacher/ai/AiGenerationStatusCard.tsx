import { Check, CheckCircle2, Circle, Loader2 } from "lucide-react";

import { Button } from "@/components/ui/button";
import {
  AI_LOCKED_REASON,
  AI_READY_BODY,
  AI_RESUMED_TEXT,
  AI_STEPS,
  AI_WAITING_TEXT,
} from "@/lib/teacher";
import { cn } from "@/lib/utils";

export interface AiGenerationStatusCardProps {
  /** Tahap dari status server; `awaiting_confirmation` tampil sebagai tahap pertama. */
  phase: "relevance_check" | "generating";
  /** "Matematika · Kelas 8 · Sedang · 10 soal · 4 opsi". */
  summary: string;
  topic: string;
  /** Permintaan dimulai sebelum halaman ini dibuka (tab lain atau muat ulang). */
  resumed?: boolean;
  cancelling?: boolean;
  onCancel: () => void;
}

/**
 * Kartu menunggu di atas editor yang terkunci (frame 3, 7F, 9A): tahap
 * Memeriksa topik → Membuat soal → Memeriksa format soal, ringkasan
 * permintaan, alasan editor terkunci, dan satu jalan keluar: Batalkan.
 */
export function AiGenerationStatusCard({
  phase,
  summary,
  topic,
  resumed = false,
  cancelling = false,
  onCancel,
}: AiGenerationStatusCardProps) {
  const active = phase === "relevance_check" ? 0 : 1;
  return (
    <section
      role="status"
      aria-live="polite"
      className="flex flex-col gap-3 rounded-lg border border-primary-100 bg-surface p-4 shadow-card"
    >
      <div className="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
        <div className="flex min-w-0 flex-col gap-1">
          <p className="flex items-center gap-2 text-base font-semibold text-text">
            <Loader2
              className="size-5 shrink-0 animate-spin text-primary-700 motion-reduce:animate-none"
              aria-hidden="true"
            />
            {AI_WAITING_TEXT}
          </p>
          {resumed ? <p className="text-sm text-text-muted">{AI_RESUMED_TEXT}</p> : null}
        </div>
        <Button
          type="button"
          variant="secondary"
          className="shrink-0"
          loading={cancelling}
          onClick={onCancel}
        >
          {cancelling ? "Membatalkan…" : "Batalkan"}
        </Button>
      </div>
      <ol className="flex flex-col gap-2 sm:flex-row sm:gap-4">
        {AI_STEPS.map((step, index) => {
          const done = index < active;
          const current = index === active;
          const Icon = done ? Check : current ? Loader2 : Circle;
          return (
            <li
              key={step}
              aria-current={current ? "step" : undefined}
              className={cn(
                "flex items-center gap-2 text-sm",
                done ? "text-success-600" : current ? "font-medium text-text" : "text-text-muted",
              )}
            >
              <Icon
                className={cn(
                  "size-4 shrink-0",
                  current && "animate-spin motion-reduce:animate-none",
                )}
                aria-hidden="true"
              />
              {step}
            </li>
          );
        })}
      </ol>
      <div className="flex flex-col gap-1 rounded-md bg-surface-muted p-3 text-sm">
        <p className="font-medium text-text">{summary}</p>
        <p className="whitespace-pre-wrap text-text-muted wrap-anywhere">Topik: {topic}</p>
      </div>
      <p className="text-sm text-text-muted">{AI_LOCKED_REASON}</p>
    </section>
  );
}

export interface AiDraftsReadyCardProps {
  count: number;
  summary: string;
  /** "29 Nov, 23.24": sampai kapan draf masih bisa ditinjau (K8). */
  expiresText?: string;
  discarding?: boolean;
  onReview: () => void;
  onDiscard: () => void;
}

/**
 * Kartu "draf soal siap ditinjau" (frame 8, 9B): hasil tidak langsung pindah
 * layar; guru memilih kapan meninjau, atau membuang draf yang tidak dipakai.
 */
export function AiDraftsReadyCard({
  count,
  summary,
  expiresText,
  discarding = false,
  onReview,
  onDiscard,
}: AiDraftsReadyCardProps) {
  return (
    <section
      role="status"
      aria-live="polite"
      className="flex flex-col gap-3 rounded-lg border border-success-600/40 bg-surface p-4 shadow-card sm:flex-row sm:items-center sm:justify-between"
    >
      <div className="flex min-w-0 items-start gap-3">
        <CheckCircle2 className="mt-0.5 size-5 shrink-0 text-success-600" aria-hidden="true" />
        <div className="flex min-w-0 flex-col gap-1">
          <p className="text-base font-semibold text-text">{count} draf soal siap ditinjau</p>
          <p className="text-sm text-text-muted">{AI_READY_BODY}</p>
          <p className="text-sm text-text-muted">
            {summary}
            {expiresText ? ` · bisa ditinjau sampai ${expiresText}` : ""}
          </p>
        </div>
      </div>
      <div className="flex shrink-0 flex-col gap-2 sm:flex-row">
        <Button type="button" variant="ghost" loading={discarding} onClick={onDiscard}>
          Buang draf
        </Button>
        <Button type="button" disabled={discarding} onClick={onReview}>
          Tinjau draf
        </Button>
      </div>
    </section>
  );
}
