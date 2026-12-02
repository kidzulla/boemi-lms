import { describe, expect, it, vi } from "vitest";

import { keepScreenAwake } from "./wake-lock";

function fakeDocument(state: DocumentVisibilityState = "visible") {
  const listeners = new Set<() => void>();
  const doc = {
    visibilityState: state,
    addEventListener: (_type: "visibilitychange", l: () => void) => void listeners.add(l),
    removeEventListener: (_type: "visibilitychange", l: () => void) => void listeners.delete(l),
  };
  return {
    doc,
    listeners,
    show: () => {
      doc.visibilityState = "visible";
      listeners.forEach((l) => l());
    },
    hide: () => {
      doc.visibilityState = "hidden";
      listeners.forEach((l) => l());
    },
  };
}

function fakeNavigator() {
  const sentinels: { released: boolean; release: () => Promise<void> }[] = [];
  const request = vi.fn(async () => {
    const s = {
      released: false,
      release: async () => {
        s.released = true;
      },
    };
    sentinels.push(s);
    return s;
  });
  return { nav: { wakeLock: { request } }, request, sentinels };
}

const tick = () => new Promise((r) => setTimeout(r, 0));

describe("keepScreenAwake", () => {
  it("meminta kunci layar saat ujian mulai dan melepasnya saat selesai", async () => {
    const { doc, listeners } = fakeDocument();
    const { nav, request, sentinels } = fakeNavigator();
    const lock = keepScreenAwake(nav, doc);
    await tick();
    expect(request).toHaveBeenCalledExactlyOnceWith("screen");
    expect(sentinels[0].released).toBe(false);

    lock.dispose();
    await tick();
    expect(sentinels[0].released).toBe(true);
    expect(listeners.size).toBe(0);
  });

  it("meminta lagi setelah halaman kembali terlihat", async () => {
    const page = fakeDocument();
    const { nav, request, sentinels } = fakeNavigator();
    const lock = keepScreenAwake(nav, page.doc);
    await tick();

    // Browser melepas kunci saat halaman tersembunyi.
    page.hide();
    sentinels[0].released = true;
    await tick();
    expect(request).toHaveBeenCalledTimes(1);

    page.show();
    await tick();
    expect(request).toHaveBeenCalledTimes(2);

    // Masih dipegang: tidak meminta dua kali.
    page.show();
    await tick();
    expect(request).toHaveBeenCalledTimes(2);
    lock.dispose();
  });

  it("tidak meminta saat halaman tersembunyi sejak awal", async () => {
    const page = fakeDocument("hidden");
    const { nav, request } = fakeNavigator();
    const lock = keepScreenAwake(nav, page.doc);
    await tick();
    expect(request).not.toHaveBeenCalled();
    page.show();
    await tick();
    expect(request).toHaveBeenCalledTimes(1);
    lock.dispose();
  });

  it("diam bila browser tidak punya API atau menolak permintaan", async () => {
    const page = fakeDocument();
    expect(() => keepScreenAwake({}, page.doc).dispose()).not.toThrow();
    expect(page.listeners.size).toBe(0);

    const request = vi.fn(async () => {
      throw new DOMException("ditolak", "NotAllowedError");
    });
    const lock = keepScreenAwake({ wakeLock: { request } }, page.doc);
    await tick();
    expect(request).toHaveBeenCalledTimes(1);
    expect(() => lock.dispose()).not.toThrow();
  });

  it("melepas kunci yang baru datang setelah ujian selesai", async () => {
    const page = fakeDocument();
    const { nav, sentinels } = fakeNavigator();
    const lock = keepScreenAwake(nav, page.doc);
    lock.dispose();
    await tick();
    expect(sentinels[0].released).toBe(true);
  });
});
