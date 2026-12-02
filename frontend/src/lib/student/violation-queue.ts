/**
 * Antrean laporan pelanggaran fokus (docs/TRD.md 6.4): dikirim berurutan,
 * gagal jaringan → coba ulang dengan backoff 1/2/4/8 s dan saat `online`,
 * disimpan di localStorage supaya laporan saat offline tidak hilang ketika
 * halaman dimuat ulang. Penghitungan tetap di server; `occurredAt` hanya catatan.
 */

import type { ViolationKind } from "@/api/client";

import { DEFAULT_BACKOFF_MS } from "./answer-queue";

export interface PendingViolation {
  kind: ViolationKind;
  occurredAt: string;
  durationMs?: number;
}

export interface ViolationQueueOptions {
  attemptId: string;
  /** Kirim satu laporan; lempar error bila gagal. Nilai balik diteruskan ke `onReported`. */
  send: (v: PendingViolation) => Promise<unknown>;
  onReported?: (v: PendingViolation, result: unknown) => void;
  /** Error yang tidak boleh diulang (403/404/409/422): antrean dikosongkan. */
  isFatal?: (error: unknown) => boolean;
  onFatal?: (error: unknown) => void;
  backoffMs?: readonly number[];
  storage?: Pick<Storage, "getItem" | "setItem" | "removeItem"> | null;
  /** Sumber event `online` (default `window`). */
  online?: Pick<Window, "addEventListener" | "removeEventListener"> | null;
}

export const violationStorageKey = (attemptId: string) => `boemi.attempt.${attemptId}.violations`;

function defaultStorage(): ViolationQueueOptions["storage"] {
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    return null;
  }
}

function defaultOnline(): ViolationQueueOptions["online"] {
  return typeof window === "undefined" ? null : window;
}

export class ViolationQueue {
  private readonly opts: ViolationQueueOptions;
  private readonly storage: ViolationQueueOptions["storage"];
  private readonly online: ViolationQueueOptions["online"];
  private readonly backoff: readonly number[];
  private pending: PendingViolation[] = [];
  private sending = false;
  private failures = 0;
  private retryTimer: ReturnType<typeof setTimeout> | null = null;
  private disposed = false;
  private readonly onOnline = () => this.flush();

  constructor(opts: ViolationQueueOptions) {
    this.opts = opts;
    this.storage = opts.storage === undefined ? defaultStorage() : opts.storage;
    this.online = opts.online === undefined ? defaultOnline() : opts.online;
    this.backoff = opts.backoffMs ?? DEFAULT_BACKOFF_MS;
    this.restore();
    this.online?.addEventListener("online", this.onOnline);
  }

  get size(): number {
    return this.pending.length;
  }

  /** Catat pelanggaran lalu kirim. */
  report(kind: ViolationKind, durationMs?: number): void {
    if (this.disposed) return;
    this.pending.push({ kind, occurredAt: new Date().toISOString(), durationMs });
    this.persist();
    this.pump();
  }

  /** Kirim ulang sekarang (kembali online). */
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
    if (this.disposed || this.sending) return;
    const next = this.pending[0];
    if (!next) return;
    this.sending = true;
    void this.deliver(next);
  }

  private async deliver(v: PendingViolation): Promise<void> {
    try {
      const result = await this.opts.send(v);
      if (this.disposed) return;
      this.sending = false;
      this.failures = 0;
      this.pending = this.pending.filter((p) => p !== v);
      this.persist();
      this.opts.onReported?.(v, result);
      this.pump();
    } catch (error) {
      if (this.disposed) return;
      this.sending = false;
      if (this.opts.isFatal?.(error)) {
        this.pending = [];
        this.persist();
        this.opts.onFatal?.(error);
        return;
      }
      this.scheduleRetry();
    }
  }

  private scheduleRetry(): void {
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

  private persist(): void {
    try {
      const key = violationStorageKey(this.opts.attemptId);
      if (this.pending.length === 0) this.storage?.removeItem(key);
      else this.storage?.setItem(key, JSON.stringify(this.pending));
    } catch {
      // localStorage penuh/diblokir: antrean tetap hidup di memori.
    }
  }

  private restore(): void {
    try {
      const raw = this.storage?.getItem(violationStorageKey(this.opts.attemptId));
      if (!raw) return;
      const parsed = JSON.parse(raw) as PendingViolation[];
      this.pending = parsed.filter(
        (p) => p && typeof p.kind === "string" && typeof p.occurredAt === "string",
      );
      if (this.pending.length > 0) this.pump();
    } catch {
      this.pending = [];
    }
  }
}
