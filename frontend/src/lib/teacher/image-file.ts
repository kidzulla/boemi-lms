import { DEFAULT_MAX_BYTES, formatBytes } from "@/components/ui/image-uploader";

/** Format yang diterima pipeline gambar (docs/TRD.md 6.9). */
export const ACCEPTED_IMAGE_TYPES = ["image/jpeg", "image/png", "image/webp"] as const;
export const ACCEPTED_LABEL = "JPG, PNG, atau WebP";
export const MAX_IMAGE_LABEL = formatBytes(DEFAULT_MAX_BYTES);

function extension(name: string): string {
  const dot = name.lastIndexOf(".");
  return dot >= 0 ? name.slice(dot + 1).toUpperCase() : "";
}

/**
 * Alasan file ditolak sebelum dikompres (desain 04b, state error), atau
 * `null` bila formatnya diterima. Contoh: "Format HEIC belum didukung. Pakai
 * JPG, PNG, atau WebP."
 */
export function rejectReason(file: Pick<File, "name" | "type">): string | null {
  if ((ACCEPTED_IMAGE_TYPES as readonly string[]).includes(file.type)) return null;
  const ext = extension(file.name) || file.type.split("/")[1]?.toUpperCase() || "ini";
  return `Format ${ext} belum didukung. Pakai ${ACCEPTED_LABEL}.`;
}

/** "4,2 MB → 310 KB setelah dikecilkan otomatis"; tanpa panah bila tidak mengecil. */
export function compressionLabel(originalBytes: number, finalBytes: number): string {
  if (finalBytes >= originalBytes) return `${formatBytes(finalBytes)}, tidak perlu dikecilkan`;
  return `${formatBytes(originalBytes)} → ${formatBytes(finalBytes)} setelah dikecilkan otomatis`;
}
