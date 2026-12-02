import { formatCountdown, remainingMs, serverOffset } from "./clock";

describe("clock", () => {
  it("computes the offset from server time", () => {
    const device = Date.parse("2026-11-17T08:00:00Z");
    expect(serverOffset("2026-11-17T08:00:30Z", device)).toBe(30_000);
    expect(serverOffset("tidak valid", device)).toBe(0);
  });

  it("counts down with the server offset, never below zero", () => {
    const device = Date.parse("2026-11-17T08:00:00Z");
    const offset = 30_000; // perangkat tertinggal 30 detik
    expect(remainingMs("2026-11-17T09:00:00Z", offset, device)).toBe(3_600_000 - 30_000);
    expect(remainingMs("2026-11-17T07:00:00Z", offset, device)).toBe(0);
  });

  it("formats mm:ss and h:mm:ss", () => {
    expect(formatCountdown(0)).toBe("00:00");
    expect(formatCountdown(59_000)).toBe("00:59");
    expect(formatCountdown(61_500)).toBe("01:02");
    expect(formatCountdown(3_600_000)).toBe("1:00:00");
    expect(formatCountdown(2 * 3_600_000 + 5 * 60_000 + 7_000)).toBe("2:05:07");
  });
});
