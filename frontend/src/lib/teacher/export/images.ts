/**
 * Images for the exported sheet (docs/TRD.md 6.17, step 3). Stored images
 * are WebP, which neither PDF nor DOCX can embed, so each one is redrawn on
 * a canvas: photos become JPEG on a white background, the logo becomes PNG.
 */

export interface PreparedImage {
  /** `data:image/...;base64,...` for the PDF builder. */
  dataUrl: string;
  /** Same bytes for the DOCX builder. */
  bytes: Uint8Array;
  type: "jpg" | "png";
  /** Pixel size after the downscale below. */
  width: number;
  height: number;
}

/** Keyed by the image URL as it appears in the sheet model. */
export type SheetImages = Map<string, PreparedImage>;

/** Thrown when any image cannot be fetched or decoded: no half-made sheet. */
export class ImageLoadError extends Error {
  constructor() {
    super("image");
    this.name = "ImageLoadError";
  }
}

/** Long edge in pixels: about 200 dpi at the widest printed size. */
const PHOTO_MAX_PX = 1200;
const LOGO_MAX_PX = 256;
const JPEG_QUALITY = 0.85;
const CONCURRENCY = 4;

export function base64ToBytes(base64: string): Uint8Array {
  const binary = atob(base64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

function decode(blob: Blob): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const url = URL.createObjectURL(blob);
    const img = new Image();
    img.onload = () => {
      URL.revokeObjectURL(url);
      resolve(img);
    };
    img.onerror = () => {
      URL.revokeObjectURL(url);
      reject(new ImageLoadError());
    };
    img.src = url;
  });
}

export async function prepareImage(url: string, kind: "photo" | "logo"): Promise<PreparedImage> {
  let blob: Blob;
  try {
    const res = await fetch(url, { credentials: "same-origin" });
    if (!res.ok) throw new ImageLoadError();
    blob = await res.blob();
  } catch {
    throw new ImageLoadError();
  }
  const img = await decode(blob);
  const max = kind === "logo" ? LOGO_MAX_PX : PHOTO_MAX_PX;
  const scale = Math.min(1, max / Math.max(img.naturalWidth, img.naturalHeight, 1));
  const width = Math.max(1, Math.round(img.naturalWidth * scale));
  const height = Math.max(1, Math.round(img.naturalHeight * scale));

  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new ImageLoadError();
  if (kind === "photo") {
    // JPEG has no alpha; transparent areas must print white, not black.
    ctx.fillStyle = "white";
    ctx.fillRect(0, 0, width, height);
  }
  ctx.drawImage(img, 0, 0, width, height);

  const type = kind === "logo" ? "png" : "jpg";
  const dataUrl =
    kind === "logo" ? canvas.toDataURL("image/png") : canvas.toDataURL("image/jpeg", JPEG_QUALITY);
  const base64 = dataUrl.slice(dataUrl.indexOf(",") + 1);
  if (!base64) throw new ImageLoadError();
  return { dataUrl, bytes: base64ToBytes(base64), type, width, height };
}

/** Fetches and converts every image, a few at a time. */
export async function prepareImages(urls: {
  logo: string | null;
  photos: string[];
}): Promise<SheetImages> {
  const jobs: { url: string; kind: "photo" | "logo" }[] = [
    ...(urls.logo ? [{ url: urls.logo, kind: "logo" as const }] : []),
    ...urls.photos.map((url) => ({ url, kind: "photo" as const })),
  ];
  const images: SheetImages = new Map();
  let next = 0;
  const worker = async () => {
    while (next < jobs.length) {
      const job = jobs[next];
      next += 1;
      if (job) images.set(job.url, await prepareImage(job.url, job.kind));
    }
  };
  await Promise.all(Array.from({ length: Math.min(CONCURRENCY, jobs.length) }, worker));
  return images;
}

/**
 * Printed size in points: natural size at 96 dpi, shrunk to fit the box,
 * never enlarged.
 */
export function fitPoints(
  image: Pick<PreparedImage, "width" | "height">,
  maxWidth: number,
  maxHeight: number,
): { width: number; height: number } {
  const naturalWidth = image.width * 0.75;
  const naturalHeight = image.height * 0.75;
  const scale = Math.min(1, maxWidth / naturalWidth, maxHeight / naturalHeight);
  return {
    width: Math.round(naturalWidth * scale * 100) / 100,
    height: Math.round(naturalHeight * scale * 100) / 100,
  };
}
