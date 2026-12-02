import { AnswerQueue, pendingStorageKey, seqStorageKey } from "./answer-queue";

function memoryStorage(initial: Record<string, string> = {}) {
  const map = new Map(Object.entries(initial));
  return {
    getItem: (k: string) => map.get(k) ?? null,
    setItem: (k: string, v: string) => void map.set(k, v),
    removeItem: (k: string) => void map.delete(k),
    dump: () => Object.fromEntries(map),
  };
}

describe("AnswerQueue", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("increments client_seq and persists it", () => {
    const storage = memoryStorage();
    const send = vi.fn().mockResolvedValue(undefined);
    const q = new AnswerQueue({ attemptId: "a1", send, storage });
    expect(q.select("q1", "o1")).toBe(1);
    expect(q.select("q2", "o2")).toBe(2);
    expect(storage.getItem(seqStorageKey("a1"))).toBe("2");
  });

  it("resumes the seq from storage so it stays monotonic after reload", () => {
    const storage = memoryStorage({ [seqStorageKey("a1")]: "41" });
    const q = new AnswerQueue({
      attemptId: "a1",
      send: vi.fn().mockResolvedValue(undefined),
      storage,
    });
    expect(q.select("q1", "o1")).toBe(42);
  });

  it("sends the latest option per question and reports saved", async () => {
    const statuses: string[] = [];
    const sent: [string, string, number][] = [];
    let resolveFirst: (() => void) | undefined;
    const send = vi.fn((qid: string, oid: string, seq: number) => {
      sent.push([qid, oid, seq]);
      return new Promise<void>((resolve) => {
        if (sent.length === 1) resolveFirst = resolve;
        else resolve();
      });
    });
    const q = new AnswerQueue({
      attemptId: "a1",
      send,
      storage: memoryStorage(),
      onStatus: (s) => statuses.push(s),
    });
    q.select("q1", "o1");
    q.select("q1", "o2"); // pilihan baru saat request pertama masih berjalan
    expect(sent).toHaveLength(1);
    resolveFirst?.();
    await vi.advanceTimersByTimeAsync(0);
    expect(sent).toEqual([
      ["q1", "o1", 1],
      ["q1", "o2", 2],
    ]);
    expect(statuses.at(-1)).toBe("saved");
    expect(q.pendingAnswers().size).toBe(0);
  });

  it("retries with backoff after a failure and persists the pending answer", async () => {
    const storage = memoryStorage();
    const send = vi
      .fn()
      .mockRejectedValueOnce(new Error("offline"))
      .mockRejectedValueOnce(new Error("offline"))
      .mockResolvedValue(undefined);
    const statuses: string[] = [];
    const q = new AnswerQueue({
      attemptId: "a1",
      send,
      storage,
      onStatus: (s) => statuses.push(s),
    });
    q.select("q1", "o1");
    await vi.advanceTimersByTimeAsync(0);
    expect(statuses.at(-1)).toBe("failed");
    expect(JSON.parse(storage.getItem(pendingStorageKey("a1")) ?? "{}")).toEqual({
      q1: { optionId: "o1", clientSeq: 1 },
    });

    await vi.advanceTimersByTimeAsync(1000); // backoff 1 s → gagal lagi
    expect(send).toHaveBeenCalledTimes(2);
    await vi.advanceTimersByTimeAsync(1999);
    expect(send).toHaveBeenCalledTimes(2);
    await vi.advanceTimersByTimeAsync(1); // backoff 2 s → berhasil
    expect(send).toHaveBeenCalledTimes(3);
    expect(statuses.at(-1)).toBe("saved");
    expect(JSON.parse(storage.getItem(pendingStorageKey("a1")) ?? "{}")).toEqual({});
  });

  it("flush retries immediately", async () => {
    const send = vi.fn().mockRejectedValueOnce(new Error("offline")).mockResolvedValue(undefined);
    const q = new AnswerQueue({ attemptId: "a1", send, storage: memoryStorage() });
    q.select("q1", "o1");
    await vi.advanceTimersByTimeAsync(0);
    expect(q.status).toBe("failed");
    q.flush();
    await vi.advanceTimersByTimeAsync(0);
    expect(send).toHaveBeenCalledTimes(2);
    expect(q.status).toBe("saved");
  });

  it("stops on fatal errors and reports them", async () => {
    const fatal = new Error("ATTEMPT_SUBMITTED");
    const send = vi.fn().mockRejectedValue(fatal);
    const onFatal = vi.fn();
    const q = new AnswerQueue({
      attemptId: "a1",
      send,
      storage: memoryStorage(),
      isFatal: (e) => e === fatal,
      onFatal,
    });
    q.select("q1", "o1");
    await vi.advanceTimersByTimeAsync(10_000);
    expect(send).toHaveBeenCalledTimes(1);
    expect(onFatal).toHaveBeenCalledWith(fatal);
  });

  it("restores pending answers from storage", () => {
    const storage = memoryStorage({
      [pendingStorageKey("a1")]: JSON.stringify({ q9: { optionId: "o3", clientSeq: 5 } }),
    });
    const send = vi.fn().mockResolvedValue(undefined);
    const q = new AnswerQueue({ attemptId: "a1", send, storage });
    expect(q.pendingAnswers().get("q9")).toEqual({ optionId: "o3", clientSeq: 5 });
    expect(q.select("q1", "o1")).toBe(6);
  });

  it("flushes pending answers as soon as the browser goes online", async () => {
    const target = new EventTarget();
    const online = {
      addEventListener: target.addEventListener.bind(target),
      removeEventListener: target.removeEventListener.bind(target),
    } as unknown as Window;
    let offline = true;
    const send = vi.fn(async () => {
      if (offline) throw new Error("network");
    });
    const statuses: string[] = [];
    const q = new AnswerQueue({
      attemptId: "a1",
      send,
      storage: memoryStorage(),
      online,
      backoffMs: [60_000],
      onStatus: (s) => statuses.push(s),
    });
    q.select("q1", "o1");
    await vi.advanceTimersByTimeAsync(0);
    expect(send).toHaveBeenCalledTimes(1);
    expect(q.status).toBe("failed");

    offline = false;
    target.dispatchEvent(new Event("online"));
    await vi.advanceTimersByTimeAsync(0);
    expect(send).toHaveBeenCalledTimes(2);
    expect(q.status).toBe("saved");
    q.dispose();
    target.dispatchEvent(new Event("online"));
    expect(send).toHaveBeenCalledTimes(2);
  });
});
