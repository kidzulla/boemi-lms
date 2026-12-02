import imageCompression from "browser-image-compression";
import { ImageIcon, Loader2, Trash2, Upload } from "lucide-react";
import { useId, useRef, useState, type ChangeEvent, type DragEvent } from "react";

import { cn } from "@/lib/utils";
import { Button } from "./button";

export interface ImageUploaderValue {
  url: string;
  name?: string;
  sizeLabel?: string;
}

export interface ImageUploaderProps {
  label: string;
  /** Daftar MIME yang diterima (JPG/PNG/WebP sesuai docs/TRD.md 6.9). */
  accept?: string;
  /** Batas ukuran sebelum dikirim, default 2 MB. */
  maxBytes?: number;
  value: ImageUploaderValue | null;
  /** Dipanggil dengan file yang sudah dikecilkan di browser. */
  onUpload: (file: File) => void | Promise<void>;
  onRemove: () => void;
  uploading?: boolean;
  /** Pesan error dari server (VALIDATION_ERROR field `file`). */
  error?: string;
  hint?: string;
  /** Teks saat kosong, mis. "Belum ada logo". */
  emptyText?: string;
  kind: "logo" | "background" | "question";
  disabled?: boolean;
  /** Tampilan ringkas (satu baris) untuk gambar opsi jawaban. */
  compact?: boolean;
}

export const DEFAULT_ACCEPT = "image/jpeg,image/png,image/webp";
export const DEFAULT_MAX_BYTES = 2 * 1024 * 1024;
export const ERROR_FORMAT = "Format harus JPG, PNG, atau WebP";
export const ERROR_SIZE = "Maksimal 2 MB";

/** docs/TRD.md 6.9 tahap 0: logo 512 px, latar 1920 px, soal/opsi 1600 px. */
const MAX_DIMENSION: Record<ImageUploaderProps["kind"], number> = {
  logo: 512,
  background: 1920,
  question: 1600,
};

/** "1,2 MB" / "340 KB" untuk label ukuran file. */
// eslint-disable-next-line react-refresh/only-export-components
export function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024)
    return `${(bytes / (1024 * 1024)).toLocaleString("id-ID", { maximumFractionDigits: 1 })} MB`;
  return `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

/**
 * Kecilkan gambar di browser sebelum diunggah (docs/TRD.md 6.9 tahap klien).
 * Bila kompresi gagal, file asli dipakai selama ukurannya masih di bawah batas.
 */
// eslint-disable-next-line react-refresh/only-export-components
export async function compressForUpload(
  file: File,
  kind: ImageUploaderProps["kind"],
  maxBytes: number,
): Promise<File> {
  try {
    const compressed = await imageCompression(file, {
      maxWidthOrHeight: MAX_DIMENSION[kind],
      maxSizeMB: 1,
      useWebWorker: true,
      initialQuality: 0.85,
    });
    return compressed.size < file.size ? compressed : file;
  } catch {
    if (file.size <= maxBytes) return file;
    throw new Error(ERROR_SIZE);
  }
}

/**
 * Pengunggah gambar (docs/DESIGN_SYSTEM.md 5): kosong (zona seret), mengompres di
 * browser, mengunggah, gagal (format/ukuran), terisi + Hapus.
 */
export function ImageUploader({
  label,
  accept = DEFAULT_ACCEPT,
  maxBytes = DEFAULT_MAX_BYTES,
  value,
  onUpload,
  onRemove,
  uploading = false,
  error,
  hint,
  emptyText,
  kind,
  disabled = false,
  compact = false,
}: ImageUploaderProps) {
  const inputId = useId();
  const inputRef = useRef<HTMLInputElement>(null);
  const [compressing, setCompressing] = useState(false);
  const [localError, setLocalError] = useState<string | undefined>();
  const [dragOver, setDragOver] = useState(false);

  const accepted = accept.split(",").map((s) => s.trim());
  const busy = compressing || uploading || disabled;
  const shownError = localError ?? error;
  const describedBy = shownError ? `${inputId}-error` : hint ? `${inputId}-hint` : undefined;

  const handleFile = async (file: File) => {
    setLocalError(undefined);
    if (!accepted.includes(file.type)) {
      setLocalError(ERROR_FORMAT);
      return;
    }
    setCompressing(true);
    try {
      const prepared = await compressForUpload(file, kind, maxBytes);
      if (prepared.size > maxBytes) {
        setLocalError(ERROR_SIZE);
        return;
      }
      await onUpload(prepared);
    } catch (e) {
      setLocalError(e instanceof Error && e.message ? e.message : ERROR_SIZE);
    } finally {
      setCompressing(false);
      if (inputRef.current) inputRef.current.value = "";
    }
  };

  const onInputChange = (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (file) void handleFile(file);
  };

  const onDrop = (e: DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    setDragOver(false);
    if (busy) return;
    const file = e.dataTransfer.files?.[0];
    if (file) void handleFile(file);
  };

  const buttonLabel = kind === "logo" ? "Unggah logo" : "Unggah gambar";

  return (
    <div className={cn("flex flex-col", compact ? "gap-1" : "gap-2")}>
      <p className={cn("text-sm font-medium text-text", compact && "sr-only")}>{label}</p>
      <input
        ref={inputRef}
        id={inputId}
        type="file"
        accept={accept}
        className="sr-only"
        aria-label={buttonLabel}
        aria-describedby={describedBy}
        aria-invalid={shownError ? true : undefined}
        disabled={busy}
        onChange={onInputChange}
      />

      {value ? (
        <div
          className={cn(
            "flex items-center gap-4 rounded-md border border-border bg-surface",
            compact ? "p-2" : "p-3",
          )}
        >
          <img
            src={value.url}
            alt=""
            className={cn(
              "shrink-0 rounded-sm bg-surface-muted object-contain",
              kind === "logo"
                ? "size-16"
                : compact
                  ? "size-12 object-cover"
                  : "h-16 w-28 object-cover",
            )}
          />
          <div className="flex min-w-0 flex-1 flex-col gap-0.5">
            <p className="truncate text-sm font-medium text-text">
              {value.name ?? "Gambar tersimpan"}
            </p>
            {value.sizeLabel ? <p className="text-xs text-text-muted">{value.sizeLabel}</p> : null}
          </div>
          <div className="flex shrink-0 gap-1">
            <Button
              type="button"
              variant="secondary"
              size="sm"
              disabled={busy}
              loading={compressing || uploading}
              onClick={() => inputRef.current?.click()}
            >
              Ganti
            </Button>
            <Button type="button" variant="ghost" size="sm" disabled={busy} onClick={onRemove}>
              <Trash2 aria-hidden="true" />
              Hapus
            </Button>
          </div>
        </div>
      ) : (
        <div
          onDragOver={(e) => {
            e.preventDefault();
            if (!busy) setDragOver(true);
          }}
          onDragLeave={() => setDragOver(false)}
          onDrop={onDrop}
          className={cn(
            "flex items-center gap-2 rounded-md border-2 border-dashed text-center",
            compact ? "flex-row justify-between p-2" : "flex-col p-6",
            dragOver ? "border-primary-500 bg-primary-50" : "border-border bg-surface-muted",
            shownError && "border-danger-600",
          )}
        >
          {compressing || uploading ? (
            <Loader2 className="size-6 animate-spin text-primary-600" aria-hidden="true" />
          ) : (
            <ImageIcon className="size-6 text-text-muted" aria-hidden="true" />
          )}
          <p className="text-sm text-text-muted" aria-live="polite">
            {compressing
              ? "Mengecilkan gambar…"
              : uploading
                ? "Mengunggah…"
                : (emptyText ?? "Belum ada gambar")}
          </p>
          <Button
            type="button"
            variant="secondary"
            size="sm"
            disabled={busy}
            onClick={() => inputRef.current?.click()}
          >
            <Upload aria-hidden="true" />
            {buttonLabel}
          </Button>
        </div>
      )}

      {shownError ? (
        <p id={`${inputId}-error`} role="alert" className="text-sm text-danger-600">
          {shownError}
        </p>
      ) : hint ? (
        <p id={`${inputId}-hint`} className="text-sm text-text-muted">
          {hint}
        </p>
      ) : null}
    </div>
  );
}
