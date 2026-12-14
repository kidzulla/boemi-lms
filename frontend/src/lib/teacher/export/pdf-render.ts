import dejavuUrl from "@/assets/fonts/dejavu/DejaVuSans.ttf?url";
import tinosBoldUrl from "@/assets/fonts/tinos/Tinos-Bold.ttf?url";
import tinosItalicUrl from "@/assets/fonts/tinos/Tinos-Italic.ttf?url";
import tinosRegularUrl from "@/assets/fonts/tinos/Tinos-Regular.ttf?url";

import type { SheetImages } from "./images";
import type { SheetModel } from "./model";
import { buildPdfDefinition, PDF_FALLBACK_FONT, PDF_FONT } from "./pdf";

/**
 * Renders the sheet to a PDF in the browser (ADR-27). This module is only
 * reached through `import()`, so pdfmake (and the font files it fetches)
 * stay out of every page bundle.
 */

export interface FontFile {
  /** Name inside pdfmake's virtual file system. */
  name: string;
  /** Fingerprinted asset URL served by this app (no CDN). */
  url: string;
}

const TINOS: FontFile[] = [
  { name: "Tinos-Regular.ttf", url: tinosRegularUrl },
  { name: "Tinos-Bold.ttf", url: tinosBoldUrl },
  { name: "Tinos-Italic.ttf", url: tinosItalicUrl },
];
const DEJAVU: FontFile = { name: "DejaVuSans.ttf", url: dejavuUrl };

export type FontLoader = (file: FontFile) => Promise<Uint8Array>;

const fetchFont: FontLoader = async (file) => {
  const res = await fetch(file.url);
  if (!res.ok) throw new Error(`font ${file.name}: ${res.status}`);
  return new Uint8Array(await res.arrayBuffer());
};

function toBase64(bytes: Uint8Array): string {
  let binary = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(binary);
}

/** Font files already handed to pdfmake in this page session. */
const loaded = new Set<string>();

/** The pdfmake document, ready to be turned into bytes. */
export async function createSheetPdf(
  model: SheetModel,
  images: SheetImages,
  loadFont: FontLoader = fetchFont,
) {
  const { definition, usesFallbackFont } = buildPdfDefinition(model, images);
  const { default: pdfMake } = await import("pdfmake/build/pdfmake");

  const files = usesFallbackFont ? [...TINOS, DEJAVU] : TINOS;
  const missing = files.filter((file) => !loaded.has(file.name));
  const data = await Promise.all(missing.map(loadFont));
  const vfs: Record<string, string> = {};
  missing.forEach((file, index) => {
    const bytes = data[index];
    if (bytes) vfs[file.name] = toBase64(bytes);
  });
  pdfMake.addVirtualFileSystem(vfs);
  missing.forEach((file) => loaded.add(file.name));

  // The sheet has no bold italic text; pdfmake still wants all four slots.
  const fonts: Record<string, Record<string, string>> = {
    [PDF_FONT]: {
      normal: "Tinos-Regular.ttf",
      bold: "Tinos-Bold.ttf",
      italics: "Tinos-Italic.ttf",
      bolditalics: "Tinos-Bold.ttf",
    },
  };
  if (loaded.has(DEJAVU.name)) {
    fonts[PDF_FALLBACK_FONT] = {
      normal: DEJAVU.name,
      bold: DEJAVU.name,
      italics: DEJAVU.name,
      bolditalics: DEJAVU.name,
    };
  }
  pdfMake.setFonts(fonts);
  // Images arrive as data URLs; nothing in the sheet may trigger a download.
  pdfMake.setUrlAccessPolicy(() => false);

  return pdfMake.createPdf(definition);
}

export async function renderPdf(model: SheetModel, images: SheetImages): Promise<Blob> {
  return (await createSheetPdf(model, images)).getBlob();
}
