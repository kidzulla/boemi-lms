/**
 * Layar tetap menyala selama ujian (docs/TRD.md 6.13, PRD 8.1 butir 10).
 * Layar HP yang mati sendiri membuat halaman `hidden`, sehingga siswa yang
 * diam membaca soal ikut terhitung melanggar. Usaha terbaik: browser tanpa
 * Screen Wake Lock API, mode hemat baterai, atau permintaan yang ditolak
 * diabaikan tanpa pesan dan tanpa menghalangi ujian.
 */

interface Sentinel {
  released: boolean;
  release: () => Promise<void>;
}

interface WakeLockNavigator {
  wakeLock?: { request: (type: "screen") => Promise<Sentinel> };
}

interface VisibilityDocument {
  visibilityState: DocumentVisibilityState;
  addEventListener: (type: "visibilitychange", listener: () => void) => void;
  removeEventListener: (type: "visibilitychange", listener: () => void) => void;
}

export interface WakeLockHandle {
  /** Lepas kunci dan berhenti memintanya lagi (ujian terkirim / halaman ditinggalkan). */
  dispose: () => void;
}

/**
 * Minta kunci layar sekarang dan minta lagi setiap halaman kembali terlihat,
 * karena browser melepasnya saat halaman tersembunyi.
 */
export function keepScreenAwake(
  nav: WakeLockNavigator = navigator as WakeLockNavigator,
  doc: VisibilityDocument = document,
): WakeLockHandle {
  const wakeLock = nav.wakeLock;
  if (!wakeLock) return { dispose: () => undefined };

  let disposed = false;
  let sentinel: Sentinel | null = null;
  let requesting = false;

  const acquire = async () => {
    if (disposed || requesting || doc.visibilityState !== "visible") return;
    if (sentinel && !sentinel.released) return;
    requesting = true;
    try {
      const next = await wakeLock.request("screen");
      if (disposed) void next.release().catch(() => undefined);
      else sentinel = next;
    } catch {
      // Ditolak (hemat baterai, tanpa izin): ujian tetap berjalan.
    } finally {
      requesting = false;
    }
  };

  const onVisibility = () => void acquire();
  doc.addEventListener("visibilitychange", onVisibility);
  void acquire();

  return {
    dispose: () => {
      disposed = true;
      doc.removeEventListener("visibilitychange", onVisibility);
      const held = sentinel;
      sentinel = null;
      if (held && !held.released) void held.release().catch(() => undefined);
    },
  };
}
