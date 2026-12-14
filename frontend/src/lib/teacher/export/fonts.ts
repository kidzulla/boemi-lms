import { FALLBACK_RANGES, PRIMARY_RANGES } from "./font-coverage";

/**
 * Which embedded PDF font can draw a character (FR-113, docs/TRD.md 6.17).
 * `primary` is Tinos, `fallback` is DejaVu Sans (symbols Tinos lacks);
 * `null` means neither can, so the PDF export is not offered.
 */
export type FontSlot = "primary" | "fallback";

function inRanges(ranges: readonly number[], cp: number): boolean {
  let lo = 0;
  let hi = ranges.length / 2 - 1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    const from = ranges[mid * 2] ?? 0;
    const to = ranges[mid * 2 + 1] ?? 0;
    if (cp < from) hi = mid - 1;
    else if (cp > to) lo = mid + 1;
    else return true;
  }
  return false;
}

export function fontSlot(cp: number): FontSlot | null {
  // Line breaks are layout, not glyphs.
  if (cp === 0x0a) return "primary";
  if (inRanges(PRIMARY_RANGES, cp)) return "primary";
  if (inRanges(FALLBACK_RANGES, cp)) return "fallback";
  return null;
}

/** `true` when every character can be drawn by one of the embedded fonts. */
export function pdfCanDraw(text: string): boolean {
  for (const ch of text) {
    if (fontSlot(ch.codePointAt(0) ?? 0) === null) return false;
  }
  return true;
}

export interface TextRun {
  text: string;
  font: FontSlot;
}

/**
 * Splits text into runs per font. Characters no font covers stay in the
 * primary run (callers check `pdfCanDraw` first).
 */
export function splitRuns(text: string): TextRun[] {
  const runs: TextRun[] = [];
  for (const ch of text) {
    const font = fontSlot(ch.codePointAt(0) ?? 0) ?? "primary";
    const last = runs[runs.length - 1];
    if (last && last.font === font) last.text += ch;
    else runs.push({ text: ch, font });
  }
  return runs;
}
