/**
 * Antrean autosave (docs/TRD.md 6.3): `client_seq` naik terus per attempt,
 * jawaban terbaru per soal menang, satu request per soal pada satu waktu,
 * gagal → coba ulang dengan backoff 1/2/4/8 detik. Antrean dan seq disimpan
 * di localStorage supaya bertahan saat halaman dimuat ulang; saat `online`
 * kembali, antrean dikirim ulang segera (S6, PRD 8.2).
 */

export type QueueStatus = "idle" | "saving" | "saved" | "failed";
export type QuestionSaveStatus = "saving" | "saved" | "failed";

export interface PendingAnswer {
  optionId: string;
  clientSeq: number;
}

export interface AnswerQueueOptions {
  attemptId: string;
  /** Kirim satu jawaban ke server; lempar error bila gagal. */
  send: (questionId: string, optionId: string, clientSeq: number) => Promise<void>;
  /** Status keseluruhan untuk `SaveIndicator`. */
  onStatus?: (status: QueueStatus, pendingCount: number) => void;
  /** Status per soal untuk `ExamOptionCard`. */
  onQuestionStatus?: (questionId: string, status: QuestionSaveStatus) => void;
  /**
   * Error yang tidak boleh diulang (mis. 409 ATTEMPT_SUBMITTED, 422): antrean
   * berhenti dan halaman yang memutuskan.
   */
  isFatal?: (error: unknown) => boolean;
  onFatal?: (error: unknown) => void;
  backoffMs?: readonly number[];
  storage?: Pick<Storage, "getItem" | "setItem" | "removeItem"> | null;
  /** Sumber event `online` → `flush()` otomatis (default `window`; `null` menonaktifkan). */
  online?: Pick<Window, "addEventListener" | "removeEventListener"> | null;
}

export const DEFAULT_BACKOFF_MS = [1000, 2000, 4000, 8000] as const;

export const seqStorageKey = (attemptId: string) => `boemi.attempt.${attemptId}.seq`;
export const pendingStorageKey = (attemptId: string) => `boemi.attempt.${attemptId}.pending`;

function defaultStorage(): AnswerQueueOptions["storage"] {
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    return null;
  }
}

function defaultOnline(): AnswerQueueOptions["online"] {
  return typeof window === "undefined" ? null : window;
}

export class AnswerQueue {
  private readonly opts: AnswerQueueOptions;
  private readonly storage: AnswerQueueOptions["storage"];
  private readonly online: AnswerQueueOptions["online"];
  private readonly backoff: readonly number[];
  private readonly onOnline = () => this.flush();
  private seq = 0;
  private readonly pending = new Map<string, PendingAnswer>();
  private readonly inFlight = new Set<string>();
  private failures = 0;
  private retryTimer: ReturnType<typeof setTimeout> | null = null;
  private disposed = false;
  private lastStatus: QueueStatus = "idle";

  constructor(opts: AnswerQueueOptions) {
    this.opts = opts;
    this.storage = opts.storage === undefined ? defaultStorage() : opts.storage;
    this.online = opts.online === undefined ? defaultOnline() : opts.online;
    this.backoff = opts.backoffMs ?? DEFAULT_BACKOFF_MS;
    this.restore();
    // Kembali online (PRD 8.2): kirim ulang yang tertunda tanpa menunggu backoff.
    this.online?.addEventListener("online", this.onOnline);
  }

  /** Jawaban yang belum terkonfirmasi server (untuk menggabungkan dengan jawaban tersimpan). */
  pendingAnswers(): ReadonlyMap<string, PendingAnswer> {
    return this.pending;
  }

  get status(): QueueStatus {
    return this.lastStatus;
  }

  /** Catat pilihan baru lalu kirim; mengembalikan `client_seq` yang dipakai. */
  select(questionId: string, optionId: string): number {
    if (this.disposed) return this.seq;
    this.seq += 1;
    this.pending.set(questionId, { optionId, clientSeq: this.seq });
    this.persist();
    this.opts.onQuestionStatus?.(questionId, "saving");
    this.pump();
    return this.seq;
  }

  /** Kirim ulang semua yang tertunda sekarang (tombol "coba lagi" / kembali online). */
  flush(): void {
    if (this.disposed) return;
    this.clearRetry();
    this.failures = 0;
    this.pump();
  }

  dispose(): void {
    this.disposed = true;
    this.clearRetry();
    this.online?.removeEventListener("online", this.onOnline);
  }

  private pump(): void {
    if (this.disposed) return;
    for (const [questionId, answer] of this.pending) {
      if (this.inFlight.has(questionId)) continue;
      this.inFlight.add(questionId);
      void this.deliver(questionId, answer);
    }
    this.emitStatus();
  }

  private async deliver(questionId: string, answer: PendingAnswer): Promise<void> {
    try {
      await this.opts.send(questionId, answer.optionId, answer.clientSeq);
      if (this.disposed) return;
      this.inFlight.delete(questionId);
      this.failures = 0;
      const current = this.pending.get(questionId);
      if (current && current.clientSeq === answer.clientSeq) {
        this.pending.delete(questionId);
        this.persist();
        this.opts.onQuestionStatus?.(questionId, "saved");
      }
      // Pilihan yang lebih baru untuk soal ini (atau soal lain) menyusul.
      this.pump();
    } catch (error) {
      if (this.disposed) return;
      this.inFlight.delete(questionId);
      if (this.opts.isFatal?.(error)) {
        this.opts.onFatal?.(error);
        this.setStatus("failed");
        return;
      }
      this.opts.onQuestionStatus?.(questionId, "failed");
      this.scheduleRetry();
    }
  }

  private scheduleRetry(): void {
    this.setStatus("failed");
    if (this.retryTimer) return;
    const delay = this.backoff[Math.min(this.failures, this.backoff.length - 1)] ?? 1000;
    this.failures += 1;
    this.retryTimer = setTimeout(() => {
      this.retryTimer = null;
      this.pump();
    }, delay);
  }

  private clearRetry(): void {
    if (this.retryTimer) {
      clearTimeout(this.retryTimer);
      this.retryTimer = null;
    }
  }

  private emitStatus(): void {
    if (this.retryTimer) return; // tetap "failed" sampai percobaan ulang berjalan
    this.setStatus(this.pending.size > 0 ? "saving" : "saved");
  }

  private setStatus(status: QueueStatus): void {
    this.lastStatus = status;
    this.opts.onStatus?.(status, this.pending.size);
  }

  private persist(): void {
    try {
      this.storage?.setItem(seqStorageKey(this.opts.attemptId), String(this.seq));
      this.storage?.setItem(
        pendingStorageKey(this.opts.attemptId),
        JSON.stringify(Object.fromEntries(this.pending)),
      );
    } catch {
      // localStorage penuh/diblokir: antrean tetap hidup di memori.
    }
  }

  private restore(): void {
    try {
      const seq = Number(this.storage?.getItem(seqStorageKey(this.opts.attemptId)) ?? "0");
      this.seq = Number.isFinite(seq) && seq > 0 ? seq : 0;
      const raw = this.storage?.getItem(pendingStorageKey(this.opts.attemptId));
      if (raw) {
        const parsed = JSON.parse(raw) as Record<string, PendingAnswer>;
        for (const [q, a] of Object.entries(parsed)) {
          if (a && typeof a.optionId === "string" && typeof a.clientSeq === "number") {
            this.pending.set(q, a);
            this.seq = Math.max(this.seq, a.clientSeq);
          }
        }
      }
    } catch {
      this.pending.clear();
    }
  }
}
