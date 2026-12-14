import type {
  AiConfigResponse,
  AiConnectionFailure,
  AiFeatureStatus,
  AiProvider,
  AiUsageCounts,
  AiUsagePeriod,
} from "@/api/client";
import type { StatusKind } from "@/components/ui/status-badge";

import { formatDateTime } from "./system";

/**
 * Teks dan aturan tampilan halaman Asisten AI (S16). Semua kalimat diambil
 * persis dari docs/DESIGN_SYSTEM.md bagian 7.
 */

/** `id` judul kartu Status fitur; fokus pindah ke sini setelah simpan atau hapus. */
export const STATUS_TITLE_ID = "ai-status-title";

export const AI_PAGE_TITLE = "Asisten AI untuk membuat soal";
export const AI_PAGE_DESCRIPTION =
  "Hubungkan layanan AI milik sekolah supaya guru bisa membuat draf soal dengan bantuan AI. Biaya pemakaian ditagih penyedia AI ke akun sekolah.";

export const PROVIDER_LABELS: Record<AiProvider, string> = {
  anthropic: "Claude (Anthropic)",
  openai: "OpenAI",
  gemini: "Gemini (Google)",
  custom: "Custom (kompatibel OpenAI)",
};

export const PROVIDER_OPTIONS = (Object.keys(PROVIDER_LABELS) as AiProvider[]).map((value) => ({
  value,
  label: PROVIDER_LABELS[value],
}));

export const STATUS_BADGE: Record<AiFeatureStatus, StatusKind> = {
  not_configured: "not_configured",
  active: "active",
  inactive: "inactive",
  problem: "problem",
};

/** Pesan per `reason` uji koneksi gagal; sama dengan pesan dari server. */
export const CONNECTION_FAILURE_MESSAGES: Record<AiConnectionFailure, string> = {
  invalid_key: "API key tidak diterima penyedia. Periksa lagi key-nya.",
  quota_exceeded: "Saldo atau kuota di akun penyedia AI habis. Isi ulang di situs penyedia.",
  unreachable: "Endpoint tidak bisa dihubungi. Periksa alamatnya dan koneksi internet server.",
  not_openai_compatible: "Endpoint ini tidak memakai format yang kompatibel dengan OpenAI.",
  timeout: "Penyedia AI tidak menjawab dalam 15 detik. Coba lagi sebentar lagi.",
  model_not_found: "Model tidak ditemukan di penyedia ini. Periksa nama modelnya.",
  model_unsupported: "Model ini tidak bisa dipakai untuk membuat soal. Pilih model lain.",
};

export const KEY_UNREADABLE_MESSAGE =
  "API key tidak bisa dibaca di server ini. Isi ulang key, lalu uji koneksi.";
export const SECRET_KEY_MISSING_MESSAGE =
  "Kunci enkripsi AI_SECRET_KEY belum diatur di .env server. Jalankan ./upgrade.sh atau lihat docs/INSTALL.md.";
export const PROBLEM_BANNER_TITLE = "Fitur AI bermasalah";
export const CONSENT_TEXT =
  "Saya memahami bahwa kelas, mata pelajaran, topik, dan pengaturan soal akan dikirim ke penyedia AI yang dipilih untuk membuat soal. Data siswa dan nilai tidak dikirim. Biaya pemakaian ditagih penyedia AI ke akun sekolah.";
export const COST_NOTE = "Perkiraan biaya. Tagihan sebenarnya mengikuti penyedia AI.";
/** Sakelar gambar soal (S20, ADR-26); bawaannya mati. */
export const FIGURES_LABEL = "Izinkan AI membuat gambar soal";
export const FIGURES_HELP =
  "Gambar berupa diagram sederhana, misalnya bangun datar atau grafik. Soal bergambar memakai lebih banyak token. Guru tetap memilih sendiri di setiap permintaan.";

/** Keterangan di kartu Status fitur (FR-86). */
export function statusDescription(config: AiConfigResponse): string {
  const verified = config.verified_at ? formatDateTime(config.verified_at) : "";
  switch (config.status) {
    case "not_configured":
      return "Guru belum melihat opsi Buat soal dengan AI. Pilih penyedia, uji koneksi, lalu simpan dan aktifkan.";
    case "active":
      return `Guru bisa membuat soal dengan AI dari editor soal room Draf. Uji koneksi terakhir berhasil ${verified}.`;
    case "inactive":
      return "Konfigurasi tetap tersimpan. Opsi Buat soal dengan AI tidak tampil di editor soal guru, dan server menolak permintaan baru.";
    case "problem": {
      if (!config.key_readable) return KEY_UNREADABLE_MESSAGE;
      const failed = config.last_error_at ? formatDateTime(config.last_error_at) : "";
      return `Panggilan terakhir gagal ${failed}. Guru melihat pesan Fitur AI sedang tidak tersedia. Uji koneksi terakhir berhasil ${verified}.`;
    }
  }
}

function isFailure(code: string): code is AiConnectionFailure {
  return code in CONNECTION_FAILURE_MESSAGES;
}

/** Penyebab untuk banner "Fitur AI bermasalah"; `null` bila status bukan Bermasalah. */
export function problemCause(config: AiConfigResponse): string | null {
  if (config.status !== "problem") return null;
  if (!config.key_readable) return KEY_UNREADABLE_MESSAGE;
  const code = config.last_error_code ?? "";
  return isFailure(code) ? CONNECTION_FAILURE_MESSAGES[code] : statusDescription(config);
}

const NUMBER = new Intl.NumberFormat("id-ID");
const USD = new Intl.NumberFormat("id-ID", { minimumFractionDigits: 2, maximumFractionDigits: 2 });
const DATE = new Intl.DateTimeFormat("id-ID", {
  day: "numeric",
  month: "short",
  year: "numeric",
  timeZone: "UTC",
});

/** "12.345" (pemisah ribuan Indonesia). */
export function formatCount(value: number): string {
  return NUMBER.format(value);
}

/**
 * Perkiraan biaya. USD dan Rupiah tidak pernah dijumlah (K6): keduanya tampil
 * berdampingan. "–" berarti tidak ada informasi harga untuk modelnya.
 */
export function formatCost(counts: Pick<AiUsageCounts, "cost_usd" | "cost_idr">): string {
  const parts: string[] = [];
  if (counts.cost_usd != null) parts.push(`US$${USD.format(counts.cost_usd)}`);
  if (counts.cost_idr != null) parts.push(`Rp${NUMBER.format(Math.round(counts.cost_idr))}`);
  return parts.length > 0 ? parts.join(" + ") : "–";
}

/** `2026-11-28` → "28 Nov 2026". Tanggal sudah tanggal lokal sekolah dari server. */
export function formatDay(day: string): string {
  const date = new Date(`${day}T00:00:00Z`);
  return Number.isNaN(date.getTime()) ? day : DATE.format(date);
}

export const PERIOD_OPTIONS: { value: AiUsagePeriod; label: string }[] = [
  { value: "today", label: "Hari ini" },
  { value: "7d", label: "7 hari" },
  { value: "30d", label: "30 hari" },
  { value: "month", label: "Bulan ini" },
];

export function isUsagePeriod(value: unknown): value is AiUsagePeriod {
  return PERIOD_OPTIONS.some((option) => option.value === value);
}

/** Teks peringatan batas token bulanan (K9); `null` di bawah 80% atau tanpa batas. */
export function monthlyLimitNotice(usage: {
  monthly_level: "ok" | "warning" | "reached";
  monthly_percent?: number | null;
}): { variant: "warning" | "danger"; text: string } | null {
  if (usage.monthly_level === "reached") {
    return {
      variant: "danger",
      text: "Batas pemakaian AI sekolah bulan ini sudah tercapai. Guru tidak bisa membuat soal dengan AI sampai bulan depan atau batas dinaikkan.",
    };
  }
  if (usage.monthly_level === "warning") {
    return {
      variant: "warning",
      text: `Pemakaian bulan ini sudah ${usage.monthly_percent ?? 80}% dari batas token sekolah.`,
    };
  }
  return null;
}

export const NO_PRICE_NOTE =
  "Tidak ada informasi harga untuk model ini. Halaman Pemakaian hanya menampilkan jumlah token.";
export const NO_PRICE_USAGE_NOTE =
  "Tidak ada informasi harga untuk model yang dipakai, jadi hanya jumlah token yang ditampilkan.";

const PRICE = new Intl.NumberFormat("id-ID", {
  minimumFractionDigits: 2,
  maximumFractionDigits: 4,
});

/**
 * Keterangan harga model tersimpan. Harga hanya dari tabel harga bawaan
 * aplikasi; super admin tidak mengisinya.
 */
export function priceNote(
  config: Pick<
    AiConfigResponse,
    "price_source" | "effective_price_input_per_mtok" | "effective_price_output_per_mtok"
  >,
): string {
  const input = config.effective_price_input_per_mtok;
  const output = config.effective_price_output_per_mtok;
  if (config.price_source !== "table" || input == null || output == null) return NO_PRICE_NOTE;
  return `Perkiraan biaya memakai harga bawaan aplikasi: US$${PRICE.format(input)} per 1 juta token masuk dan US$${PRICE.format(output)} per 1 juta token keluar.`;
}

const TOKENS_PER_MILLION = 1_000_000;

/** Batas token bulanan diisi dalam juta: 1 berarti 1.000.000 token. */
export function millionsToTokens(millions: number | null): number | null {
  return millions === null ? null : Math.round(millions * TOKENS_PER_MILLION);
}

export function tokensToMillions(tokens: number | null | undefined): number | null {
  return tokens == null ? null : tokens / TOKENS_PER_MILLION;
}

/** `true` bila ada pemakaian token tetapi tidak satu pun punya perkiraan biaya. */
export function usageHasNoPrice(
  totals: Pick<AiUsageCounts, "cost_usd" | "cost_idr" | "input_tokens" | "output_tokens">,
): boolean {
  return (
    totals.cost_usd == null &&
    totals.cost_idr == null &&
    totals.input_tokens + totals.output_tokens > 0
  );
}

export { formatDateTime };
