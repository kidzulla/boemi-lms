import { ViolationQueue, violationStorageKey } from "./violation-queue";

function memoryStorage(initial: Record<string, string> = {}) {
  const map = new Map(Object.entries(initial));
  return {
    getItem: (k: string) => map.get(k) ?? null,
    setItem: (k: string, v: string) => void map.set(k, v),
    removeItem: (k: string) => void map.delete(k),
  };
}

function fakeOnline() {
  const target = new EventTarget();
  return {
    online: {
      addEventListener: target.addEventListener.bind(target),
      removeEventListener: target.removeEventListener.bind(target),
    } as unknown as Window,
    goOnline: () => target.dispatchEvent(new Event("online")),
  };
}

describe("ViolationQueue", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("sends reports in order and clears them from storage", async () => {
    const storage = memoryStorage();
    const sent: string[] = [];
    const send = vi.fn(async (v: { kind: string }) => {
      sent.push(v.kind);
      return { outcome: "warning" };
    });
    const onReported = vi.fn();
    const q = new ViolationQueue({ attemptId: "a1", send, storage, online: null, onReported });
    q.report("tab_hidden", 3000);
    q.report("window_blur");
    expect(storage.getItem(violationStorageKey("a1"))).toContain("window_blur");
    await vi.runAllTimersAsync();
    expect(sent).toEqual(["tab_hidden", "window_blur"]);
    expect(onReported).toHaveBeenCalledTimes(2);
    expect(onReported.mock.calls[0]?.[1]).toEqual({ outcome: "warning" });
    expect(storage.getItem(violationStorageKey("a1"))).toBeNull();
    expect(q.size).toBe(0);
  });

  it("retries with backoff while offline and flushes on online", async () => {
    const storage = memoryStorage();
    let offline = true;
    const send = vi.fn(async () => {
      if (offline) throw new Error("network");
      return {};
    });
    const o = fakeOnline();
    const q = new ViolationQueue({
      attemptId: "a1",
      send,
      storage,
      online: o.online,
      backoffMs: [1000, 2000],
    });
    q.report("tab_hidden");
    await vi.advanceTimersByTimeAsync(0);
    expect(send).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(1000);
    expect(send).toHaveBeenCalledTimes(2);
    await vi.advanceTimersByTimeAsync(2000);
    expect(send).toHaveBeenCalledTimes(3);
    expect(storage.getItem(violationStorageKey("a1"))).toContain("tab_hidden");

    offline = false;
    o.goOnline();
    await vi.runAllTimersAsync();
    expect(send).toHaveBeenCalledTimes(4);
    expect(q.size).toBe(0);
    expect(storage.getItem(violationStorageKey("a1"))).toBeNull();
  });

  it("restores pending reports after a reload and drops them on a fatal error", async () => {
    const storage = memoryStorage({
      [violationStorageKey("a1")]: JSON.stringify([
        { kind: "page_closed", occurredAt: "2026-11-17T08:00:00.000Z" },
      ]),
    });
    const send = vi.fn().mockRejectedValue(new Error("409"));
    const onFatal = vi.fn();
    const q = new ViolationQueue({
      attemptId: "a1",
      send,
      storage,
      online: null,
      isFatal: () => true,
      onFatal,
    });
    expect(q.size).toBe(1);
    await vi.runAllTimersAsync();
    expect(send).toHaveBeenCalledTimes(1);
    expect(onFatal).toHaveBeenCalledTimes(1);
    expect(q.size).toBe(0);
    expect(storage.getItem(violationStorageKey("a1"))).toBeNull();
  });
});
