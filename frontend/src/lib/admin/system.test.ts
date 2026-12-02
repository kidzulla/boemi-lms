import type { components } from "@/api/schema";

import { backupHealth, diskWarning, formatBytes, updateCaption } from "./system";

type SystemResponse = components["schemas"]["SystemResponse"];

function base(over: Partial<SystemResponse> = {}): SystemResponse {
  return {
    app_version: "1.0.0",
    server_now: "2026-11-18T03:00:00Z",
    backup: { last_success_at: "2026-11-17T18:00:03Z", last_failure_at: null, readable: true },
    disk: { total_bytes: 40 * 1024 ** 3, free_bytes: 30 * 1024 ** 3, used_percent: 25 },
    update: { status: "up_to_date", latest_version: null, release_url: null, checked_at: null },
    ...over,
  };
}

describe("formatBytes", () => {
  it("uses Indonesian decimals and binary units", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(12.3 * 1024 ** 3)).toBe("12,3 GB");
  });
});

describe("backupHealth", () => {
  it("is ok for a recent success", () => {
    expect(backupHealth(base())).toBe("ok");
  });
  it("flags a failure newer than the last success", () => {
    expect(
      backupHealth(
        base({
          backup: {
            last_success_at: "2026-11-16T18:00:00Z",
            last_failure_at: "2026-11-17T18:00:00Z",
            readable: true,
          },
        }),
      ),
    ).toBe("failed");
  });
  it("flags never, stale and unreadable", () => {
    expect(
      backupHealth(
        base({ backup: { last_success_at: null, last_failure_at: null, readable: true } }),
      ),
    ).toBe("never");
    expect(
      backupHealth(
        base({
          backup: {
            last_success_at: "2026-11-15T18:00:00Z",
            last_failure_at: null,
            readable: true,
          },
        }),
      ),
    ).toBe("stale");
    expect(
      backupHealth(
        base({ backup: { last_success_at: null, last_failure_at: null, readable: false } }),
      ),
    ).toBe("unreadable");
  });
});

describe("updateCaption / diskWarning", () => {
  it("names the new version", () => {
    expect(
      updateCaption(
        base({
          update: {
            status: "available",
            latest_version: "1.1.0",
            release_url: null,
            checked_at: null,
          },
        }),
      ),
    ).toBe("Versi 1.1.0 tersedia");
    expect(
      updateCaption(
        base({
          update: { status: "disabled", latest_version: null, release_url: null, checked_at: null },
        }),
      ),
    ).toContain("dimatikan");
  });
  it("warns above 75% disk use", () => {
    expect(diskWarning(base())).toBe(false);
    expect(
      diskWarning(base({ disk: { total_bytes: 100, free_bytes: 20, used_percent: 80 } })),
    ).toBe(true);
  });
});
