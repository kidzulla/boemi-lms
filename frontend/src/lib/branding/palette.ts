// Konversi warna ditulis sendiri (sRGB ↔ OKLab/OKLCH, Björn Ottosson) supaya
// halaman ujian tetap di bawah anggaran 150 KB gzip (docs/TRD.md 8); hasilnya
// sama dengan culori (diuji di palette.test.ts).

interface Rgb {
  r: number;
  g: number;
  b: number;
}
interface Oklch {
  l: number;
  c: number;
  h: number;
}

function hexToRgb(hex: string): Rgb {
  const n = Number.parseInt((normalizeHex(hex) ?? "#000000").slice(1), 16);
  return { r: ((n >> 16) & 255) / 255, g: ((n >> 8) & 255) / 255, b: (n & 255) / 255 };
}

function formatHex({ r, g, b }: Rgb): string {
  const to = (v: number) =>
    Math.round(Math.min(Math.max(v, 0), 1) * 255)
      .toString(16)
      .padStart(2, "0");
  return `#${to(r)}${to(g)}${to(b)}`;
}

function toLinear(v: number): number {
  const a = Math.abs(v);
  return a <= 0.04045 ? v / 12.92 : Math.sign(v) * Math.pow((a + 0.055) / 1.055, 2.4);
}

function fromLinear(v: number): number {
  const a = Math.abs(v);
  return a > 0.0031308 ? Math.sign(v) * (1.055 * Math.pow(a, 1 / 2.4) - 0.055) : v * 12.92;
}

function rgbToOklch({ r, g, b }: Rgb): Oklch {
  const lr = toLinear(r);
  const lg = toLinear(g);
  const lb = toLinear(b);
  const l = Math.cbrt(0.412221469470763 * lr + 0.5363325372617348 * lg + 0.0514459932675022 * lb);
  const m = Math.cbrt(0.2119034958178252 * lr + 0.6806995506452344 * lg + 0.1073969535369406 * lb);
  const s = Math.cbrt(0.0883024591900564 * lr + 0.2817188391361215 * lg + 0.6299787016738222 * lb);
  const L = 0.210454268309314 * l + 0.7936177747023054 * m - 0.0040720430116193 * s;
  const A = 1.9779985324311684 * l - 2.42859224204858 * m + 0.450593709617411 * s;
  const B = 0.0259040424655478 * l + 0.7827717124575296 * m - 0.8086757549230774 * s;
  const c = Math.sqrt(A * A + B * B);
  const h = (Math.atan2(B, A) * 180) / Math.PI;
  return { l: L, c, h: h < 0 ? h + 360 : h };
}

function oklchToRgb({ l: L, c, h }: Oklch): Rgb {
  const rad = (h * Math.PI) / 180;
  const A = c * Math.cos(rad);
  const B = c * Math.sin(rad);
  const l = Math.pow(L + 0.3963377773761749 * A + 0.2158037573099136 * B, 3);
  const m = Math.pow(L - 0.1055613458156586 * A - 0.0638541728258133 * B, 3);
  const s = Math.pow(L - 0.0894841775298119 * A - 1.2914855480194092 * B, 3);
  return {
    r: fromLinear(4.0767416360759583 * l - 3.3077115392580629 * m + 0.2309699031821043 * s),
    g: fromLinear(-1.2684379732850315 * l + 2.6097573492876882 * m - 0.341319376002657 * s),
    b: fromLinear(-0.0041960761386756 * l - 0.7034186179359363 * m + 1.7076146940746117 * s),
  };
}

function displayable({ r, g, b }: Rgb): boolean {
  const ok = (v: number) => v >= 0 && v <= 1;
  return ok(r) && ok(g) && ok(b);
}

/** Kurangi chroma (L dan hue tetap) sampai warna masuk gamut sRGB. */
function clampChroma(color: Oklch): Rgb {
  const rgb = oklchToRgb(color);
  if (displayable(rgb)) return rgb;
  let lo = 0;
  let hi = color.c;
  for (let i = 0; i < 24; i++) {
    const mid = (lo + hi) / 2;
    if (displayable(oklchToRgb({ ...color, c: mid }))) lo = mid;
    else hi = mid;
  }
  return oklchToRgb({ ...color, c: lo });
}

/**
 * Semua perhitungan warna merek (ADR-10, docs/DESIGN_SYSTEM.md 3). File ini
 * satu-satunya tempat literal hex boleh ada di `src/` (lihat eslint.config.js).
 */

export const PALETTE_STEPS = [
  "50",
  "100",
  "200",
  "300",
  "400",
  "500",
  "600",
  "700",
  "800",
  "900",
] as const;

export type PaletteStep = (typeof PALETTE_STEPS)[number];
export type Palette = Record<PaletteStep, string>;

/** Warna populer di form Profil & Tampilan Sekolah; semua lolos kontras AA. */
export const PRESET_COLORS: ReadonlyArray<{ name: string; hex: string }> = [
  { name: "Hijau papan", hex: "#1f5c4a" },
  { name: "Biru", hex: "#1f55d1" },
  { name: "Biru tua", hex: "#1d3a6e" },
  { name: "Ungu", hex: "#5e3bb0" },
  { name: "Merah marun", hex: "#8a1c3c" },
  { name: "Merah", hex: "#b42318" },
  { name: "Oranye bata", hex: "#a3480f" },
  { name: "Abu arang", hex: "#374151" },
];

const HEX_RE = /^#?([0-9a-f]{6})$/i;
const SHORT_HEX_RE = /^#?([0-9a-f]{3})$/i;

/** `true` bila `#rrggbb` (atau `#rgb`) valid, tanpa memandang huruf besar. */
export function isHexColor(value: string): boolean {
  return HEX_RE.test(value.trim()) || SHORT_HEX_RE.test(value.trim());
}

/** Normalkan ke `#rrggbb` huruf kecil; `null` bila bukan hex valid. */
export function normalizeHex(value: string): string | null {
  const v = value.trim();
  const long = HEX_RE.exec(v);
  if (long) return `#${long[1].toLowerCase()}`;
  const short = SHORT_HEX_RE.exec(v);
  if (short) {
    const [r, g, b] = short[1].toLowerCase();
    return `#${r}${r}${g}${g}${b}${b}`;
  }
  return null;
}

/**
 * Kurva lightness OKLCH acuan per tingkat (sekitar warna merek dengan L ≈ 0,48).
 * Tingkat 600 selalu = warna masukan; tingkat lain digeser proporsional supaya
 * 50 tetap ≈ 0,97 dan 900 tetap ≈ 0,25.
 */
const CANON_L: Record<PaletteStep, number> = {
  "50": 0.97,
  "100": 0.93,
  "200": 0.87,
  "300": 0.79,
  "400": 0.69,
  "500": 0.58,
  "600": 0.48,
  "700": 0.4,
  "800": 0.32,
  "900": 0.25,
};
const L_LIGHT_END = CANON_L["50"];
const L_DARK_END = CANON_L["900"];
const CHROMA_LIGHT_END = 0.18;
const CHROMA_DARK_END = 0.65;

function lerp(a: number, b: number, t: number): number {
  return a + (b - a) * t;
}

/** Bangkitkan skala 50–900 dari satu warna merek: 600 = masukan, hue tetap. */
export function buildPalette(hex: string): Palette {
  const normalized = normalizeHex(hex) ?? "#000000";
  const base = rgbToOklch(hexToRgb(normalized));
  const baseL = Math.min(Math.max(base.l, 0), 1);
  const baseC = base.c;
  const hue = base.h;

  // Rentang geser: bila warna masukan sudah sangat terang/gelap, sisakan ruang kecil.
  const lightSpan = Math.max(L_LIGHT_END - baseL, 0.02);
  const darkSpan = Math.max(baseL - L_DARK_END, 0.02);
  const canon600 = CANON_L["600"];

  const palette = {} as Palette;
  for (const step of PALETTE_STEPS) {
    if (step === "600") {
      palette[step] = normalized;
      continue;
    }
    const canon = CANON_L[step];
    let l: number;
    let c: number;
    if (canon > canon600) {
      const t = (canon - canon600) / (L_LIGHT_END - canon600);
      l = baseL + lightSpan * t;
      c = baseC * lerp(1, CHROMA_LIGHT_END, t);
    } else {
      const t = (canon600 - canon) / (canon600 - L_DARK_END);
      l = baseL - darkSpan * t;
      c = baseC * lerp(1, CHROMA_DARK_END, t);
    }
    palette[step] = formatHex(clampChroma({ l: Math.min(Math.max(l, 0), 1), c, h: hue }));
  }
  return palette;
}

function channelLuminance(value: number): number {
  return value <= 0.03928 ? value / 12.92 : Math.pow((value + 0.055) / 1.055, 2.4);
}

/** Luminansi relatif WCAG 2 (0 hitam … 1 putih). */
export function relativeLuminance(hex: string): number {
  const color = hexToRgb(hex);
  return (
    0.2126 * channelLuminance(color.r) +
    0.7152 * channelLuminance(color.g) +
    0.0722 * channelLuminance(color.b)
  );
}

/** Rasio kontras WCAG antara teks putih dan latar `hex` (1 … 21). */
export function contrastRatioWithWhite(hex: string): number {
  const l = relativeLuminance(hex);
  return (1 + 0.05) / (l + 0.05);
}

export const AA_MIN_CONTRAST = 4.5;

/** Lolos WCAG AA untuk teks putih di atas warna ini (≥ 4,5:1). */
export function passesAA(hex: string): boolean {
  return contrastRatioWithWhite(hex) >= AA_MIN_CONTRAST;
}

/** Nama variabel CSS Tailwind v4 untuk tiap tingkat (`--color-primary-600`). */
export function cssVarsFor(palette: Palette): Record<string, string> {
  const vars: Record<string, string> = {};
  for (const step of PALETTE_STEPS) vars[`--color-primary-${step}`] = palette[step];
  return vars;
}

export interface Hsv {
  /** 0–360 */
  h: number;
  /** 0–1 */
  s: number;
  /** 0–1 */
  v: number;
}

/** Konversi hex → HSV untuk area gradasi & slider rona `BrandColorField`. */
export function hexToHsv(hex: string): Hsv {
  const { r, g, b } = hexToRgb(hex);
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const d = max - min;
  let h = 0;
  if (d !== 0) {
    if (max === r) h = ((g - b) / d) % 6;
    else if (max === g) h = (b - r) / d + 2;
    else h = (r - g) / d + 4;
    h *= 60;
    if (h < 0) h += 360;
  }
  return { h, s: max === 0 ? 0 : d / max, v: max };
}

/** Konversi HSV → `#rrggbb`. */
export function hsvToHex({ h, s, v }: Hsv): string {
  const c = v * s;
  const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
  const m = v - c;
  let r = 0;
  let g = 0;
  let b = 0;
  if (h < 60) [r, g, b] = [c, x, 0];
  else if (h < 120) [r, g, b] = [x, c, 0];
  else if (h < 180) [r, g, b] = [0, c, x];
  else if (h < 240) [r, g, b] = [0, x, c];
  else if (h < 300) [r, g, b] = [x, 0, c];
  else [r, g, b] = [c, 0, x];
  return formatHex({ r: r + m, g: g + m, b: b + m });
}

/** Warna murni (S=V=1) untuk rona tertentu; latar area gradasi. */
export function pureHueHex(h: number): string {
  return hsvToHex({ h, s: 1, v: 1 });
}

/** Warna default token (`--color-primary-600` di tokens.css) saat belum ada warna sekolah. */
export const DEFAULT_PRIMARY_HEX = "#1f55d1";
export const WHITE_HEX = "#ffffff";
