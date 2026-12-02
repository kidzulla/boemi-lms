import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";

import type {
  MonitorParticipantEvent,
  MonitorRoomClosedEvent,
  MonitorSnapshot,
} from "@/api/client";
import type { LiveStatus } from "@/components/monitor/LiveStatusBadge";
import { applyParticipantEvent, mergeRoomSnapshot } from "./model";
import { fetchSnapshot, monitorKeys } from "./queries";

/**
 * Pembaruan real-time dashboard pengawas (S13, ADR-16, docs/TRD.md 6.11):
 * satu stream SSE untuk semua room di daftar. Data stream ditulis ke cache
 * TanStack Query yang sama dengan polling snapshot, jadi tabel, filter, dan
 * bunyi + toast (FR-61) tidak tahu dari mana datanya datang.
 *
 * - `event: snapshot` mengganti seluruh data (juga setelah tersambung ulang).
 * - `event: participant` mengganti satu baris (room + siswa).
 * - `event: room_closed` memuat ulang snapshot room itu sekali, lalu room
 *   itu tidak diperbarui lagi (FR-64).
 * - Gagal 3 kali berturut-turut → polling snapshot 10 detik dan SSE dicoba
 *   lagi tiap 60 detik; kembali online → langsung dicoba lagi (FR-60).
 */

export const EVENTS_URL = "/api/v1/monitor/events";
/** Gagal berturut-turut sebelum pindah ke polling 10 detik. */
export const SSE_FAILURES_BEFORE_POLLING = 3;
/** Jeda sebelum mencoba lagi setelah gagal ke-1 dan ke-2. */
export const SSE_RETRY_DELAYS_MS = [1_000, 3_000] as const;
/** Saat polling, SSE dicoba lagi tiap 60 detik. */
export const SSE_RETRY_FROM_POLLING_MS = 60_000;

/** `connecting`: membuka / menyambung ulang; `live`: SSE; `polling`: cadangan. */
export type StreamMode = "connecting" | "live" | "polling";

export type EventSourceClass = new (url: string) => EventSource;

function defaultEventSource(): EventSourceClass | undefined {
  return typeof window !== "undefined" && "EventSource" in window ? window.EventSource : undefined;
}

/** Badge status koneksi (FR-60) dari mode stream dan hasil polling. */
export function liveStatusOf(mode: StreamMode, pollingFailed: boolean): LiveStatus {
  if (mode === "live") return "live";
  if (mode === "connecting") return "reconnecting";
  return pollingFailed ? "reconnecting" : "polling";
}

/**
 * Membuka stream untuk `codes` dan menjaga cache snapshot tetap baru.
 * Tanpa `EventSource` (browser lama, tes) langsung `polling`.
 */
export function useMonitorStream(
  codes: readonly string[],
  EventSourceImpl: EventSourceClass | undefined = defaultEventSource(),
): StreamMode {
  const client = useQueryClient();
  const key = codes.join(",");
  // Mode milik daftar kode tertentu: daftar baru = stream baru, mulai lagi dari `connecting`.
  const [state, setState] = useState<{ key: string; mode: StreamMode }>({
    key,
    mode: "connecting",
  });

  useEffect(() => {
    if (!EventSourceImpl || key === "") return;
    const queryKey = monitorKeys.snapshot(key.split(","));
    const setMode = (mode: StreamMode) => setState({ key, mode });
    let source: EventSource | null = null;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let failures = 0;
    let polling = false;
    let live = false;

    const update = (fn: (old: MonitorSnapshot) => MonitorSnapshot) =>
      client.setQueryData<MonitorSnapshot>(queryKey, (old) => (old ? fn(old) : old));

    const connect = () => {
      clearTimeout(timer);
      source?.close();
      const es = new EventSourceImpl(`${EVENTS_URL}?codes=${encodeURIComponent(key)}`);
      source = es;
      es.addEventListener("snapshot", (e) => {
        failures = 0;
        polling = false;
        live = true;
        client.setQueryData<MonitorSnapshot>(queryKey, JSON.parse((e as MessageEvent).data));
        setMode("live");
      });
      es.addEventListener("participant", (e) => {
        const event = JSON.parse((e as MessageEvent).data) as MonitorParticipantEvent;
        update((old) => applyParticipantEvent(old, event));
      });
      es.addEventListener("room_closed", (e) => {
        const { code } = JSON.parse((e as MessageEvent).data) as MonitorRoomClosedEvent;
        fetchSnapshot([code])
          .then((fresh) => update((old) => mergeRoomSnapshot(old, code, fresh)))
          // Polling atau snapshot berikutnya memperbaikinya.
          .catch(() => undefined);
      });
      es.onerror = () => {
        // EventSource menyambung sendiri tanpa batas; jedanya diatur di sini.
        es.close();
        if (source !== es) return;
        source = null;
        live = false;
        failures += 1;
        if (polling || failures >= SSE_FAILURES_BEFORE_POLLING) {
          polling = true;
          setMode("polling");
          timer = setTimeout(connect, SSE_RETRY_FROM_POLLING_MS);
        } else {
          setMode("connecting");
          timer = setTimeout(connect, SSE_RETRY_DELAYS_MS[failures - 1]);
        }
      };
    };

    const onOnline = () => {
      if (!live) connect();
    };
    const onOffline = () => {
      // Koneksi lama bisa diam tanpa error; saat online lagi stream selalu dibuka ulang
      // supaya diawali snapshot baru (data akurat tanpa memuat ulang halaman).
      live = false;
      if (!polling) setMode("connecting");
    };
    connect();
    window.addEventListener("online", onOnline);
    window.addEventListener("offline", onOffline);
    return () => {
      clearTimeout(timer);
      source?.close();
      source = null;
      window.removeEventListener("online", onOnline);
      window.removeEventListener("offline", onOffline);
    };
  }, [key, client, EventSourceImpl]);

  if (!EventSourceImpl) return "polling";
  return state.key === key ? state.mode : "connecting";
}
