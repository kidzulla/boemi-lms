/** Warna contoh untuk Storybook dan tes (literal hex hanya boleh di folder ini). */
export const SAMPLE_COLORS = {
  /** Biru laut yang lolos kontras AA. */
  blue: "#2d6a9f",
  /** Kuning emas: teks putih di atasnya < 4,5:1. */
  lowContrast: "#ffd700",
  /** Merah bata lain yang valid. */
  red: "#b42318",
  /** Ungu dari daftar warna populer. */
  purple: "#5e3bb0",
  /** Hijau papan dari daftar warna populer. */
  green: "#1f5c4a",
  /** Kode yang bukan hex. */
  invalid: "#zz0000",
} as const;
