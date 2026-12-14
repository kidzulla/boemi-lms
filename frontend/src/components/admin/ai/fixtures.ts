import type { AiConfigResponse, AiUsageResponse } from "@/api/client";

/** Data contoh untuk story dan tes komponen Asisten AI. Semua nama dan angka tiruan. */

export const notConfigured: AiConfigResponse = {
  status: "not_configured",
  secret_key_configured: true,
  key_readable: false,
  daily_limit: 5,
  max_questions_per_request: 30,
  figures_enabled: false,
  enabled: false,
};

export const activeConfig: AiConfigResponse = {
  status: "active",
  secret_key_configured: true,
  provider: "anthropic",
  model: "model-a",
  api_key_hint: "sk-…a1b2",
  key_readable: true,
  price_currency: "USD",
  price_source: "table",
  effective_price_input_per_mtok: 2,
  effective_price_output_per_mtok: 10,
  daily_limit: 5,
  max_questions_per_request: 30,
  figures_enabled: false,
  enabled: true,
  verified_at: "2026-11-28T02:14:00Z",
  consented_at: "2026-11-28T02:15:00Z",
  consented_by_name: "Operator Sekolah",
  updated_at: "2026-11-28T02:15:00Z",
};

export const inactiveConfig: AiConfigResponse = {
  ...activeConfig,
  status: "inactive",
  enabled: false,
};

export const problemConfig: AiConfigResponse = {
  ...activeConfig,
  status: "problem",
  last_error_code: "quota_exceeded",
  last_error_at: "2026-11-28T05:40:00Z",
};

export const unreadableKeyConfig: AiConfigResponse = {
  ...activeConfig,
  status: "problem",
  key_readable: false,
};

export const customConfig: AiConfigResponse = {
  ...activeConfig,
  provider: "custom",
  base_url: "https://ai.contoh.com/v1",
  model: "model-sekolah",
  // A model that is not in the price table: tokens only.
  price_currency: "IDR",
  price_source: "unknown",
  effective_price_input_per_mtok: null,
  effective_price_output_per_mtok: null,
  monthly_token_limit: 2000000,
};

export const secretMissing: AiConfigResponse = {
  ...notConfigured,
  secret_key_configured: false,
};

export const emptyUsage: AiUsageResponse = {
  period: "30d",
  from: "2026-10-30",
  to: "2026-11-28",
  totals: { succeeded: 0, failed: 0, blocked: 0, questions: 0, input_tokens: 0, output_tokens: 0 },
  teachers: 0,
  items: [],
  month_tokens_used: 0,
  monthly_level: "ok",
};

export const filledUsage: AiUsageResponse = {
  period: "30d",
  from: "2026-10-30",
  to: "2026-11-28",
  totals: {
    succeeded: 42,
    failed: 3,
    blocked: 2,
    questions: 410,
    input_tokens: 96500,
    output_tokens: 214300,
    cost_usd: 2.34,
  },
  teachers: 3,
  items: [
    {
      teacher_id: "t-1",
      full_name: "Guru Contoh Satu",
      succeeded: 20,
      failed: 1,
      blocked: 1,
      questions: 200,
      input_tokens: 48000,
      output_tokens: 110000,
      cost_usd: 1.2,
    },
    {
      teacher_id: "t-2",
      full_name: "Guru Contoh Dua",
      succeeded: 14,
      failed: 2,
      blocked: 0,
      questions: 130,
      input_tokens: 30500,
      output_tokens: 70300,
      cost_usd: 1.14,
    },
    {
      teacher_id: "t-3",
      full_name: "Guru Contoh Tiga",
      succeeded: 8,
      failed: 0,
      blocked: 1,
      questions: 80,
      input_tokens: 18000,
      output_tokens: 34000,
    },
  ],
  month_tokens_used: 310800,
  monthly_token_limit: 2000000,
  monthly_percent: 15,
  monthly_level: "ok",
};

/** Model tanpa informasi harga: token tercatat, tidak ada perkiraan biaya. */
export const noPriceUsage: AiUsageResponse = {
  ...filledUsage,
  totals: { ...filledUsage.totals, cost_usd: null },
  items: filledUsage.items.map((item) => ({ ...item, cost_usd: null })),
};
