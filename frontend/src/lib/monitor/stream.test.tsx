import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, renderHook } from "@testing-library/react";
import type { ReactNode } from "react";

import type { MonitorParticipantEvent, MonitorSnapshot } from "@/api/client";
import {
  PARTICIPANTS,
  PARTICIPANTS_B_CLOSED,
  ROOM_A,
  ROOM_B,
  ROOM_B_CLOSED,
  SERVER_NOW,
} from "@/components/monitor/fixtures";
import { applyParticipantEvent, mergeRoomSnapshot, rowKey } from "./model";
import type * as QueriesModule from "./queries";
import { monitorKeys } from "./queries";
import {
  SSE_RETRY_DELAYS_MS,
  SSE_RETRY_FROM_POLLING_MS,
  liveStatusOf,
  useMonitorStream,
  type EventSourceClass,
} from "./stream";

const fetchSnapshot = vi.fn<(codes: readonly string[]) => Promise<MonitorSnapshot>>();
vi.mock("./queries", async (importActual) => {
  const actual = await importActual<typeof QueriesModule>();
  return { ...actual, fetchSnapshot: (codes: readonly string[]) => fetchSnapshot(codes) };
});

/** EventSource palsu: tes memicu event dan error sendiri. */
class FakeEventSource {
  static all: FakeEventSource[] = [];
  readonly url: string;
  closed = false;
  onerror: (() => void) | null = null;
  private listeners = new Map<string, ((e: MessageEvent) => void)[]>();

  constructor(url: string) {
    this.url = url;
    FakeEventSource.all.push(this);
  }

  static get last(): FakeEventSource {
    const last = FakeEventSource.all.at(-1);
    if (!last) throw new Error("belum ada EventSource");
    return last;
  }

  addEventListener(name: string, fn: (e: MessageEvent) => void) {
    this.listeners.set(name, [...(this.listeners.get(name) ?? []), fn]);
  }

  close() {
    this.closed = true;
  }

  emit(name: string, data: unknown) {
    for (const fn of this.listeners.get(name) ?? []) {
      fn(new MessageEvent(name, { data: JSON.stringify(data) }));
    }
  }

  fail() {
    this.onerror?.();
  }
}

const Fake = FakeEventSource as unknown as EventSourceClass;
const CODES = [ROOM_A.code, ROOM_B.code];
const SNAPSHOT: MonitorSnapshot = {
  server_now: SERVER_NOW,
  rooms: [ROOM_A, ROOM_B],
  items: PARTICIPANTS,
};

function setup(codes: string[] = CODES) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const wrapper = ({ children }: { children: ReactNode }) => (
    <QueryClientProvider client={client}>{children}</QueryClientProvider>
  );
  const hook = renderHook(({ list }) => useMonitorStream(list, Fake), {
    wrapper,
    initialProps: { list: codes },
  });
  const cached = () => client.getQueryData<MonitorSnapshot>(monitorKeys.snapshot(codes));
  return { hook, client, cached };
}

beforeEach(() => {
  vi.useFakeTimers();
  FakeEventSource.all = [];
  fetchSnapshot.mockReset();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("useMonitorStream (S13, FR-59, FR-60)", () => {
  it("satu stream untuk semua room; snapshot → Langsung dan mengisi cache", () => {
    const { hook, cached } = setup();
    expect(FakeEventSource.all).toHaveLength(1);
    expect(FakeEventSource.last.url).toBe("/api/v1/monitor/events?codes=K7M4QX%2CP3HW9R");
    expect(hook.result.current).toBe("connecting");
    act(() => FakeEventSource.last.emit("snapshot", SNAPSHOT));
    expect(hook.result.current).toBe("live");
    expect(cached()).toEqual(SNAPSHOT);
  });

  it("event participant mengganti satu baris di cache", () => {
    const { cached } = setup();
    act(() => FakeEventSource.last.emit("snapshot", SNAPSHOT));
    const target = PARTICIPANTS.find((p) => p.status === "in_progress" && !p.needs_attention);
    if (!target) throw new Error("fixture");
    const event: MonitorParticipantEvent = {
      cause: "violation",
      server_now: SERVER_NOW,
      item: { ...target, violation_count: 1, needs_attention: true },
    };
    act(() => FakeEventSource.last.emit("participant", event));
    const row = cached()?.items.find((p) => rowKey(p) === rowKey(target));
    expect(row?.needs_attention).toBe(true);
    expect(cached()?.items).toHaveLength(PARTICIPANTS.length);
  });

  it("room_closed memuat ulang snapshot room itu saja", async () => {
    fetchSnapshot.mockResolvedValue({
      server_now: SERVER_NOW,
      rooms: [ROOM_B_CLOSED],
      items: PARTICIPANTS_B_CLOSED.filter((p) => p.room_code === ROOM_B.code),
    });
    const { cached } = setup();
    act(() => FakeEventSource.last.emit("snapshot", SNAPSHOT));
    await act(async () => {
      FakeEventSource.last.emit("room_closed", {
        code: ROOM_B.code,
        closed_at: ROOM_B_CLOSED.closed_at,
      });
      await Promise.resolve();
    });
    expect(fetchSnapshot).toHaveBeenCalledWith([ROOM_B.code]);
    expect(cached()?.rooms.map((r) => r.status)).toEqual(["active", "closed"]);
  });

  it("3 kali gagal → polling, lalu SSE dicoba lagi tiap 60 detik", () => {
    const { hook } = setup();
    act(() => FakeEventSource.last.fail());
    expect(hook.result.current).toBe("connecting");
    act(() => vi.advanceTimersByTime(SSE_RETRY_DELAYS_MS[0]));
    expect(FakeEventSource.all).toHaveLength(2);
    act(() => FakeEventSource.last.fail());
    act(() => vi.advanceTimersByTime(SSE_RETRY_DELAYS_MS[1]));
    expect(FakeEventSource.all).toHaveLength(3);
    act(() => FakeEventSource.last.fail());
    expect(hook.result.current).toBe("polling");
    expect(FakeEventSource.all.every((es) => es.closed)).toBe(true);

    // Tidak ada percobaan sebelum 60 detik.
    act(() => vi.advanceTimersByTime(SSE_RETRY_FROM_POLLING_MS - 1));
    expect(FakeEventSource.all).toHaveLength(3);
    act(() => vi.advanceTimersByTime(1));
    expect(FakeEventSource.all).toHaveLength(4);
    // Gagal sekali saat polling → tetap polling, 60 detik lagi.
    act(() => FakeEventSource.last.fail());
    expect(hook.result.current).toBe("polling");
    act(() => vi.advanceTimersByTime(SSE_RETRY_FROM_POLLING_MS));
    act(() => FakeEventSource.last.emit("snapshot", SNAPSHOT));
    expect(hook.result.current).toBe("live");
  });

  it("kembali online langsung mencoba SSE lagi", () => {
    const { hook } = setup();
    act(() => FakeEventSource.last.fail());
    act(() => window.dispatchEvent(new Event("offline")));
    expect(hook.result.current).toBe("connecting");
    act(() => window.dispatchEvent(new Event("online")));
    expect(FakeEventSource.all).toHaveLength(2);
    act(() => FakeEventSource.last.emit("snapshot", SNAPSHOT));
    expect(hook.result.current).toBe("live");
  });

  it("daftar room berubah → stream lama ditutup, stream baru dibuka", () => {
    const { hook } = setup();
    act(() => FakeEventSource.last.emit("snapshot", SNAPSHOT));
    const first = FakeEventSource.last;
    hook.rerender({ list: [ROOM_A.code] });
    expect(first.closed).toBe(true);
    expect(FakeEventSource.last.url).toBe("/api/v1/monitor/events?codes=K7M4QX");
    expect(hook.result.current).toBe("connecting");
  });

  it("tanpa room tidak membuka stream; unmount menutupnya", () => {
    setup([]);
    expect(FakeEventSource.all).toHaveLength(0);
    const { hook } = setup();
    hook.unmount();
    expect(FakeEventSource.last.closed).toBe(true);
  });

  it("tanpa EventSource (browser lama) langsung polling", () => {
    const client = new QueryClient();
    const { result } = renderHook(() => useMonitorStream(CODES, undefined), {
      wrapper: ({ children }) => (
        <QueryClientProvider client={client}>{children}</QueryClientProvider>
      ),
    });
    expect(result.current).toBe("polling");
  });
});

describe("badge status koneksi (FR-60)", () => {
  it("Langsung / Menyambung ulang… / Diperbarui tiap 10 detik", () => {
    expect(liveStatusOf("live", false)).toBe("live");
    expect(liveStatusOf("connecting", false)).toBe("reconnecting");
    expect(liveStatusOf("polling", false)).toBe("polling");
    expect(liveStatusOf("polling", true)).toBe("reconnecting");
  });
});

describe("penggabungan event ke snapshot (docs/TRD.md 6.11)", () => {
  const notStarted = PARTICIPANTS.find(
    (p) => p.status === "not_started" && p.room_code === ROOM_A.code,
  );

  it("siswa mulai: baris diganti dan jumlah masuk naik", () => {
    if (!notStarted) throw new Error("fixture");
    const next = applyParticipantEvent(SNAPSHOT, {
      cause: "started",
      server_now: "2026-11-22T02:21:00Z",
      item: { ...notStarted, status: "in_progress", started_at: "2026-11-22T02:21:00Z" },
    });
    expect(next.server_now).toBe("2026-11-22T02:21:00Z");
    expect(next.rooms[0]?.entered_count).toBe(ROOM_A.entered_count + 1);
    expect(next.items.find((p) => rowKey(p) === rowKey(notStarted))?.status).toBe("in_progress");
    expect(next.items).toHaveLength(SNAPSHOT.items.length);
  });

  it("siswa luar kelas sasaran ditambahkan; room ditutup tidak diperbarui", () => {
    const base = PARTICIPANTS[0];
    if (!base) throw new Error("fixture");
    const outsider = {
      ...base,
      student_id: "0190a1b2-0000-7000-8000-999999999999",
      full_name: "Siswa Kelas Lain",
      room_code: ROOM_A.code,
    };
    const added = applyParticipantEvent(SNAPSHOT, {
      cause: "started",
      server_now: SERVER_NOW,
      item: outsider,
    });
    expect(added.items).toHaveLength(SNAPSHOT.items.length + 1);

    const closed = { ...SNAPSHOT, rooms: [ROOM_A, ROOM_B_CLOSED] };
    const event: MonitorParticipantEvent = {
      cause: "submitted",
      server_now: SERVER_NOW,
      item: { ...outsider, room_code: ROOM_B.code },
    };
    expect(applyParticipantEvent(closed, event)).toBe(closed);
  });

  it("mergeRoomSnapshot hanya mengganti room yang ditutup", () => {
    const fresh: MonitorSnapshot = {
      server_now: SERVER_NOW,
      rooms: [ROOM_B_CLOSED],
      items: PARTICIPANTS_B_CLOSED.filter((p) => p.room_code === ROOM_B.code),
    };
    const merged = mergeRoomSnapshot(SNAPSHOT, ROOM_B.code, fresh);
    expect(merged.rooms).toEqual([ROOM_A, ROOM_B_CLOSED]);
    expect(merged.items.filter((p) => p.room_code === ROOM_A.code)).toEqual(
      SNAPSHOT.items.filter((p) => p.room_code === ROOM_A.code),
    );
    expect(merged.items.filter((p) => p.room_code === ROOM_B.code)).toEqual(fresh.items);
  });
});
