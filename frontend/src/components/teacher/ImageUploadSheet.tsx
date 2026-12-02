import { Check, CircleCheck, FileImage, ImageIcon, Info, Loader2, Upload } from "lucide-react";
import { useEffect, useId, useRef, useState, type DragEvent } from "react";

import type { ImageUploadResponse } from "@/api/client";
import { Banner } from "@/components/ui/banner";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  DEFAULT_ACCEPT,
  DEFAULT_MAX_BYTES,
  compressForUpload,
} from "@/components/ui/image-uploader";
import { ACCEPTED_LABEL, MAX_IMAGE_LABEL, compressionLabel, rejectReason } from "@/lib/teacher";
import { cn } from "@/lib/utils";

/** Gambar soal atau gambar untuk opsi tertentu ("C"). */
export type UploadTarget = { kind: "question" } | { kind: "option"; letter: string };

export type UploadSheetState =
  | { step: "pick" }
  | { step: "working"; phase: "compressing" | "uploading"; fileName: string }
  | { step: "error"; fileName: string; message: string }
  | {
      step: "done";
      fileName: string;
      sizeLabel: string;
      previewUrl: string;
      image: ImageUploadResponse;
    };

export interface ImageUploadSheetProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  target: UploadTarget;
  /** `POST /uploads/images` dengan file yang sudah dikecilkan. */
  upload: (file: File) => Promise<ImageUploadResponse>;
  /** "Pakai gambar": gambar terunggah dipasang ke soal/opsi. */
  onUse: (image: ImageUploadResponse, sizeLabel: string) => void;
  /** State awal (story/tes); default memilih gambar. */
  initialState?: UploadSheetState;
}

export const PICK_FIRST = "Pilih gambar dulu";

function errorText(err: unknown): string {
  return err instanceof Error && err.message ? err.message : "Gambar gagal diunggah. Coba lagi.";
}

/**
 * Sheet unggah gambar (desain 04b): dialog di desktop, bottom sheet di HP.
 * State: pilih, mengecilkan/mengunggah, ditolak (mis. HEIC), terunggah dengan
 * ukuran sebelum → sesudah dikecilkan. Kompresi browser lalu server memakai
 * pipeline yang sama dengan `ImageUploader` (docs/TRD.md 6.9).
 */
export function ImageUploadSheet({
  open,
  onOpenChange,
  target,
  upload,
  onUse,
  initialState,
}: ImageUploadSheetProps) {
  const inputId = useId();
  const inputRef = useRef<HTMLInputElement>(null);
  const [state, setState] = useState<UploadSheetState>(initialState ?? { step: "pick" });
  const [dragOver, setDragOver] = useState(false);
  const isQuestion = target.kind === "question";
  const working = state.step === "working";

  useEffect(() => {
    if (open) setState(initialState ?? { step: "pick" });
    // Hanya saat dibuka ulang; initialState dipakai story.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  const handleFile = async (file: File) => {
    const reason = rejectReason(file);
    if (reason) {
      setState({ step: "error", fileName: file.name, message: reason });
      return;
    }
    setState({ step: "working", phase: "compressing", fileName: file.name });
    try {
      const prepared = await compressForUpload(file, "question", DEFAULT_MAX_BYTES);
      if (prepared.size > DEFAULT_MAX_BYTES) {
        setState({
          step: "error",
          fileName: file.name,
          message: `Ukuran file maksimal ${MAX_IMAGE_LABEL}, juga setelah dikecilkan.`,
        });
        return;
      }
      setState({ step: "working", phase: "uploading", fileName: file.name });
      const image = await upload(prepared);
      setState({
        step: "done",
        fileName: file.name,
        sizeLabel: compressionLabel(file.size, prepared.size),
        previewUrl: image.thumb_url || image.url,
        image,
      });
    } catch (err) {
      setState({ step: "error", fileName: file.name, message: errorText(err) });
    } finally {
      if (inputRef.current) inputRef.current.value = "";
    }
  };

  const pick = () => inputRef.current?.click();
  const onDrop = (e: DragEvent<HTMLButtonElement>) => {
    e.preventDefault();
    setDragOver(false);
    const file = e.dataTransfer.files?.[0];
    if (file && !working) void handleFile(file);
  };

  const title = isQuestion ? "Gambar soal" : `Gambar untuk opsi ${target.letter}`;

  return (
    <Dialog open={open} onOpenChange={(o) => (working ? undefined : onOpenChange(o))}>
      <DialogContent
        size="md"
        hideClose={working}
        className="max-md:bottom-0 max-md:top-auto max-md:w-full max-md:max-w-none max-md:translate-y-0 max-md:rounded-b-none max-md:px-4 max-md:pb-4"
      >
        <span
          aria-hidden="true"
          className="-mb-2 -mt-2 h-1 w-10 self-center rounded-full bg-neutral-300 md:hidden"
        />
        <DialogHeader>
          <DialogTitle>{title}</DialogTitle>
          <DialogDescription className="sr-only">
            Pilih gambar {ACCEPTED_LABEL} dari perangkat. Gambar dikecilkan otomatis sebelum
            diunggah.
          </DialogDescription>
        </DialogHeader>

        <ul className="flex flex-col gap-2 rounded-md bg-surface-muted px-4 py-3 text-sm text-text-muted">
          <li className="flex items-start gap-2">
            <FileImage className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
            <span>
              Format <b className="text-text">{ACCEPTED_LABEL}</b>
            </span>
          </li>
          <li className="flex items-start gap-2">
            <Upload className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
            <span>
              Ukuran file maksimal <b className="text-text">{MAX_IMAGE_LABEL}</b>
            </span>
          </li>
          <li className="flex items-start gap-2">
            <Check className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
            <span>
              Gambar dikecilkan di perangkat sebelum diunggah, lalu dikompres lagi di server supaya
              hemat kuota siswa
            </span>
          </li>
          <li className="flex items-start gap-2">
            <Info className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
            <span>
              {isQuestion
                ? "Gambar tampil di atas teks soal"
                : "Opsi boleh berisi teks, gambar, atau keduanya"}
            </span>
          </li>
        </ul>

        <input
          ref={inputRef}
          id={inputId}
          type="file"
          accept={DEFAULT_ACCEPT}
          className="sr-only"
          tabIndex={-1}
          aria-hidden="true"
          onChange={(e) => {
            const file = e.target.files?.[0];
            if (file) void handleFile(file);
          }}
        />

        {state.step === "pick" || state.step === "working" ? (
          <button
            type="button"
            onClick={pick}
            disabled={working}
            onDragOver={(e) => {
              e.preventDefault();
              if (!working) setDragOver(true);
            }}
            onDragLeave={() => setDragOver(false)}
            onDrop={onDrop}
            className={cn(
              "flex min-h-36 w-full flex-col items-center justify-center gap-1 rounded-md border-2 border-dashed p-4 text-center text-sm text-text-muted disabled:cursor-wait",
              dragOver ? "border-primary-500 bg-primary-50" : "border-border bg-surface-muted",
            )}
          >
            {working ? (
              <>
                <Loader2 className="size-6 animate-spin text-primary-600" aria-hidden="true" />
                <b className="text-base text-text" aria-live="polite">
                  {state.phase === "compressing" ? "Mengecilkan gambar…" : "Mengunggah…"}
                </b>
                <span className="max-w-full truncate">{state.fileName}</span>
              </>
            ) : (
              <>
                <ImageIcon className="size-6" aria-hidden="true" />
                <b className="text-base text-text">
                  <span className="md:hidden">Pilih dari galeri atau kamera</span>
                  <span className="hidden md:inline">Pilih gambar dari perangkat</span>
                </b>
                <span>
                  <span className="md:hidden">Ketuk untuk membuka galeri</span>
                  <span className="hidden md:inline">atau seret gambar ke sini</span>
                </span>
              </>
            )}
          </button>
        ) : null}

        {state.step === "error" ? (
          <div className="flex flex-col gap-3">
            <Banner variant="danger" title="Gambar tidak bisa dipakai">
              {state.fileName}. {state.message}
            </Banner>
            <Button type="button" variant="secondary" onClick={pick}>
              Pilih gambar lain
            </Button>
          </div>
        ) : null}

        {state.step === "done" ? (
          <div className="flex flex-col gap-3">
            <img
              src={state.previewUrl}
              alt="Pratinjau gambar terpilih"
              className="h-44 w-full rounded-md bg-surface-muted object-contain"
            />
            <div className="flex items-center justify-between gap-3">
              <span className="flex min-w-0 flex-col">
                <b className="truncate text-sm font-semibold text-text">{state.fileName}</b>
                <span className="text-xs text-text-muted">{state.sizeLabel}</span>
              </span>
              <span
                aria-live="polite"
                className="inline-flex shrink-0 items-center gap-1 text-sm font-medium text-success-600"
              >
                <CircleCheck className="size-4" aria-hidden="true" />
                Terunggah
              </span>
            </div>
          </div>
        ) : null}

        <div className="flex flex-wrap items-center justify-end gap-2">
          {state.step !== "done" ? (
            <span className="mr-auto text-sm text-text-muted">{PICK_FIRST}</span>
          ) : (
            <Button type="button" variant="secondary" onClick={pick}>
              Ganti gambar
            </Button>
          )}
          {state.step !== "done" ? (
            <Button
              type="button"
              variant="secondary"
              disabled={working}
              onClick={() => onOpenChange(false)}
            >
              Batal
            </Button>
          ) : null}
          <Button
            type="button"
            disabled={state.step !== "done"}
            onClick={() => {
              if (state.step !== "done") return;
              onUse(state.image, state.sizeLabel);
              onOpenChange(false);
            }}
          >
            Pakai gambar
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
