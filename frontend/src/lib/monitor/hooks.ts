import { useCallback, useEffect, useRef, useState } from "react";

import { MONITOR_MAX_ROOMS, loadRooms, loadSoundOn, saveRooms, saveSoundOn } from "./storage";

/** Daftar Room ID yang diawasi pengguna ini, tersimpan di perangkat (FR-55). */
export function useMonitorRooms(userId: string) {
  const [codes, setCodes] = useState<string[]>(() => loadRooms(userId));

  useEffect(() => setCodes(loadRooms(userId)), [userId]);

  const update = useCallback(
    (fn: (prev: string[]) => string[]) =>
      setCodes((prev) => {
        const next = fn(prev);
        saveRooms(userId, next);
        return next;
      }),
    [userId],
  );

  /** Kode sudah ada → tidak berubah; urutan = urutan ditambahkan. */
  const add = useCallback(
    (code: string) =>
      update((prev) =>
        prev.includes(code) || prev.length >= MONITOR_MAX_ROOMS ? prev : [...prev, code],
      ),
    [update],
  );
  const remove = useCallback(
    (code: string) => update((prev) => prev.filter((c) => c !== code)),
    [update],
  );
  const removeMany = useCallback(
    (gone: string[]) => update((prev) => prev.filter((c) => !gone.includes(c))),
    [update],
  );

  return { codes, add, remove, removeMany, full: codes.length >= MONITOR_MAX_ROOMS };
}

type AudioCtor = typeof AudioContext;

function audioCtor(): AudioCtor | undefined {
  if (typeof window === "undefined") return undefined;
  const w = window as unknown as { AudioContext?: AudioCtor; webkitAudioContext?: AudioCtor };
  return w.AudioContext ?? w.webkitAudioContext;
}

/**
 * Bunyi peringatan (FR-61): dua nada pendek lewat Web Audio, tanpa file
 * audio. Browser baru mengizinkan suara setelah ada interaksi, jadi
 * `AudioContext` dibuka pada ketukan/klik/tombol pertama di halaman.
 */
export function useAlertSound() {
  const [enabled, setEnabled] = useState(loadSoundOn);
  const ctxRef = useRef<AudioContext | null>(null);

  useEffect(() => {
    const Ctor = audioCtor();
    if (!Ctor) return;
    const unlock = () => {
      if (!ctxRef.current) ctxRef.current = new Ctor();
      void ctxRef.current.resume();
    };
    window.addEventListener("pointerdown", unlock, { once: true });
    window.addEventListener("keydown", unlock, { once: true });
    return () => {
      window.removeEventListener("pointerdown", unlock);
      window.removeEventListener("keydown", unlock);
      void ctxRef.current?.close();
      ctxRef.current = null;
    };
  }, []);

  const toggle = useCallback(() => {
    setEnabled((on) => {
      saveSoundOn(!on);
      return !on;
    });
  }, []);

  const play = useCallback(() => {
    const ctx = ctxRef.current;
    if (!enabled || !ctx || ctx.state !== "running") return;
    const start = ctx.currentTime;
    [880, 660].forEach((freq, i) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = "sine";
      osc.frequency.value = freq;
      const t = start + i * 0.18;
      gain.gain.setValueAtTime(0.0001, t);
      gain.gain.exponentialRampToValueAtTime(0.25, t + 0.02);
      gain.gain.exponentialRampToValueAtTime(0.0001, t + 0.16);
      osc.connect(gain).connect(ctx.destination);
      osc.start(t);
      osc.stop(t + 0.17);
    });
  }, [enabled]);

  return { enabled, toggle, play };
}

/** Milidetik sejak `since`, diperbarui tiap detik (hitung mundur sisa waktu). */
export function useElapsed(since: number | undefined): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, []);
  return since ? Math.max(0, now - since) : 0;
}
