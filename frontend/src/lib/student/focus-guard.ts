/**
 * Mode fokus di klien (docs/TRD.md 6.4, PRD 8.1): dengarkan `visibilitychange`
 * dan `blur`/`focus`; kehilangan fokus lebih lama dari ambang (dari server,
 * `FOCUS_BLUR_THRESHOLD_MS`) dilaporkan sebagai `tab_hidden` / `window_blur`.
 * `pagehide` memanggil `onPageHide` supaya halaman mengirim beacon
 * `page_closed`. Selama guard hidup, `beforeunload` meminta browser menampilkan
 * dialog konfirmasi bawaannya saat siswa menutup tab, reload, atau keluar dari
 * halaman ujian (teksnya ditentukan browser, tidak bisa diganti). Hanya DOM,
 * tanpa React, supaya mudah diuji.
 */

import type { ViolationKind } from "@/api/client";

export interface FocusGuardOptions {
  /** Ambang kehilangan fokus (ms); di bawah ini dianggap popup sistem sesaat. */
  thresholdMs: number;
  onViolation: (kind: ViolationKind, durationMs: number) => void;
  /** Dipanggil saat `pagehide` (tab ditutup, reload, navigasi keluar). */
  onPageHide?: () => void;
  /** Sumber waktu monotonik untuk tes. */
  now?: () => number;
  /** `document`/`window` pengganti untuk tes. */
  doc?: Document;
  win?: Window;
}

export interface FocusGuard {
  /** Berhenti mendengarkan (halaman terkunci, attempt terkirim, unmount). */
  dispose: () => void;
}

/**
 * Pasang pendengar fokus. `visibilitychange` adalah sumber utama (pindah tab,
 * minimize, pindah aplikasi di HP); `blur` hanya dihitung saat dokumen masih
 * terlihat (pindah jendela aplikasi di desktop) supaya satu kejadian tidak
 * dilaporkan dua kali.
 */
export function createFocusGuard(opts: FocusGuardOptions): FocusGuard {
  const doc = opts.doc ?? document;
  const win = opts.win ?? window;
  const now = opts.now ?? (() => Date.now());
  let hiddenSince: number | null = null;
  let blurredSince: number | null = null;
  let disposed = false;

  const report = (kind: ViolationKind, since: number) => {
    const duration = Math.max(0, now() - since);
    if (duration > opts.thresholdMs) opts.onViolation(kind, duration);
  };

  const onVisibility = () => {
    if (disposed) return;
    if (doc.visibilityState === "hidden") {
      if (hiddenSince === null) hiddenSince = now();
      // Jendela yang blur lalu disembunyikan dihitung satu kali saja.
      blurredSince = null;
    } else if (hiddenSince !== null) {
      const since = hiddenSince;
      hiddenSince = null;
      report("tab_hidden", since);
    }
  };
  const onBlur = () => {
    if (disposed || doc.visibilityState === "hidden") return;
    if (blurredSince === null) blurredSince = now();
  };
  const onFocus = () => {
    if (disposed || blurredSince === null) return;
    const since = blurredSince;
    blurredSince = null;
    if (hiddenSince === null) report("window_blur", since);
  };
  const onPageHide = () => {
    if (disposed) return;
    opts.onPageHide?.();
  };
  // Browser only shows its built-in "leave site?" prompt; custom text is ignored.
  const onBeforeUnload = (event: BeforeUnloadEvent) => {
    if (disposed) return;
    event.preventDefault();
    // Legacy Chrome/Edge/Safari still need `returnValue` set to show the prompt.
    event.returnValue = "";
  };

  doc.addEventListener("visibilitychange", onVisibility);
  win.addEventListener("blur", onBlur);
  win.addEventListener("focus", onFocus);
  win.addEventListener("pagehide", onPageHide);
  win.addEventListener("beforeunload", onBeforeUnload);

  return {
    dispose: () => {
      disposed = true;
      doc.removeEventListener("visibilitychange", onVisibility);
      win.removeEventListener("blur", onBlur);
      win.removeEventListener("focus", onFocus);
      win.removeEventListener("pagehide", onPageHide);
      win.removeEventListener("beforeunload", onBeforeUnload);
    },
  };
}
