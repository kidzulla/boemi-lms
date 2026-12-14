import { describe, expect, it } from "vitest";

import type { AiConfigResponse } from "@/api/client";

import {
  CONNECTION_FAILURE_MESSAGES,
  KEY_UNREADABLE_MESSAGE,
  formatCost,
  formatCount,
  formatDay,
  isUsagePeriod,
  millionsToTokens,
  monthlyLimitNotice,
  NO_PRICE_NOTE,
  priceNote,
  problemCause,
  tokensToMillions,
  usageHasNoPrice,
  statusDescription,
} from "./ai";

export const baseConfig: AiConfigResponse = {
  status: "not_configured",
  secret_key_configured: true,
  key_readable: false,
  daily_limit: 5,
  max_questions_per_request: 30,
  figures_enabled: false,
  enabled: false,
};

const active: AiConfigResponse = {
  ...baseConfig,
  status: "active",
  provider: "anthropic",
  model: "model-a",
  api_key_hint: "sk-…a1b2",
  key_readable: true,
  enabled: true,
  verified_at: "2026-11-28T02:14:00Z",
};

describe("statusDescription", () => {
  it("explains each status with the approved copy", () => {
    expect(statusDescription(baseConfig)).toBe(
      "Guru belum melihat opsi Buat soal dengan AI. Pilih penyedia, uji koneksi, lalu simpan dan aktifkan.",
    );
    expect(statusDescription(active)).toMatch(
      /^Guru bisa membuat soal dengan AI dari editor soal room Draf\. Uji koneksi terakhir berhasil .+\.$/,
    );
    expect(statusDescription({ ...active, status: "inactive", enabled: false })).toMatch(
      /^Konfigurasi tetap tersimpan\./,
    );
  });

  it("names an unreadable key as the problem", () => {
    const config: AiConfigResponse = { ...active, status: "problem", key_readable: false };
    expect(statusDescription(config)).toBe(KEY_UNREADABLE_MESSAGE);
    expect(problemCause(config)).toBe(KEY_UNREADABLE_MESSAGE);
  });
});

describe("problemCause", () => {
  it("is null unless the status is problem", () => {
    expect(problemCause(active)).toBeNull();
    expect(problemCause(baseConfig)).toBeNull();
  });

  it("maps a known error code to its message and falls back for unknown codes", () => {
    const problem: AiConfigResponse = {
      ...active,
      status: "problem",
      last_error_code: "quota_exceeded",
      last_error_at: "2026-11-28T03:00:00Z",
    };
    expect(problemCause(problem)).toBe(CONNECTION_FAILURE_MESSAGES.quota_exceeded);
    expect(problemCause({ ...problem, last_error_code: "model_unsupported" })).toBe(
      "Model ini tidak bisa dipakai untuk membuat soal. Pilih model lain.",
    );
    expect(problemCause({ ...problem, last_error_code: "provider_error" })).toMatch(
      /^Panggilan terakhir gagal /,
    );
  });
});

describe("formatCost", () => {
  it("shows a dash when no price is known", () => {
    expect(formatCost({})).toBe("–");
    expect(formatCost({ cost_usd: null, cost_idr: null })).toBe("–");
  });

  it("formats each currency and never sums them", () => {
    expect(formatCost({ cost_usd: 1.5 })).toBe("US$1,50");
    expect(formatCost({ cost_idr: 12000.4 })).toBe("Rp12.000");
    expect(formatCost({ cost_usd: 0.6, cost_idr: 12000 })).toBe("US$0,60 + Rp12.000");
    expect(formatCost({ cost_usd: 0 })).toBe("US$0,00");
  });
});

describe("formatting helpers", () => {
  it("formats counts and days in Indonesian", () => {
    expect(formatCount(1234567)).toBe("1.234.567");
    expect(formatDay("2026-11-28")).toBe("28 Nov 2026");
    expect(formatDay("bukan-tanggal")).toBe("bukan-tanggal");
  });

  it("recognises usage periods", () => {
    expect(isUsagePeriod("7d")).toBe(true);
    expect(isUsagePeriod("tahun")).toBe(false);
    expect(isUsagePeriod(undefined)).toBe(false);
  });

  it("describes the built-in price, or says there is none", () => {
    expect(
      priceNote({
        price_source: "table",
        effective_price_input_per_mtok: 0.1,
        effective_price_output_per_mtok: 0.5,
      }),
    ).toBe(
      "Perkiraan biaya memakai harga bawaan aplikasi: US$0,10 per 1 juta token masuk dan US$0,50 per 1 juta token keluar.",
    );
    expect(priceNote({ price_source: "unknown" })).toBe(NO_PRICE_NOTE);
    expect(priceNote({})).toBe(NO_PRICE_NOTE);
  });

  it("converts the monthly limit between millions and tokens", () => {
    expect(millionsToTokens(1)).toBe(1_000_000);
    expect(millionsToTokens(0.5)).toBe(500_000);
    expect(millionsToTokens(null)).toBeNull();
    expect(tokensToMillions(2_000_000)).toBe(2);
    expect(tokensToMillions(250_000)).toBe(0.25);
    expect(tokensToMillions(null)).toBeNull();
    expect(tokensToMillions(undefined)).toBeNull();
  });

  it("knows when usage has tokens but no price", () => {
    expect(usageHasNoPrice({ input_tokens: 10, output_tokens: 5 })).toBe(true);
    expect(usageHasNoPrice({ input_tokens: 10, output_tokens: 5, cost_usd: 0 })).toBe(false);
    // An empty period is not "no price": there is simply nothing to price.
    expect(usageHasNoPrice({ input_tokens: 0, output_tokens: 0 })).toBe(false);
  });
});

describe("monthlyLimitNotice", () => {
  it("is silent below 80% or without a limit", () => {
    expect(monthlyLimitNotice({ monthly_level: "ok", monthly_percent: 40 })).toBeNull();
    expect(monthlyLimitNotice({ monthly_level: "ok" })).toBeNull();
  });

  it("warns from 80% and reports the limit as reached at 100%", () => {
    expect(monthlyLimitNotice({ monthly_level: "warning", monthly_percent: 83 })).toEqual({
      variant: "warning",
      text: "Pemakaian bulan ini sudah 83% dari batas token sekolah.",
    });
    expect(monthlyLimitNotice({ monthly_level: "reached", monthly_percent: 125 })?.variant).toBe(
      "danger",
    );
  });
});
