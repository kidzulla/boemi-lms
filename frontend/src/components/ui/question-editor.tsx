import { ArrowDown, ArrowUp, ImageIcon, ImagePlus, Plus, Trash2, X } from "lucide-react";
import {
  useEffect,
  useId,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
  type FormEvent,
  type Ref,
} from "react";

import type { ImageUploadResponse, QuestionInputBody, TeacherQuestion } from "@/api/client";
import { ImageUploadSheet, type UploadTarget } from "@/components/teacher/ImageUploadSheet";
import { cn } from "@/lib/utils";
import { Button } from "./button";
import { formatBytes } from "./image-uploader";

export const MIN_OPTIONS = 2;
export const LOCKED_MESSAGE = "Soal tidak bisa diubah setelah ujian diaktifkan";

export interface EditorImage {
  key: string;
  url: string;
  thumbUrl: string;
  sizeLabel?: string;
}

export interface EditorOption {
  localId: string;
  body: string;
  image: EditorImage | null;
  isCorrect: boolean;
}

/** Kendali dari halaman: simpan sebelum pindah soal. */
export interface QuestionEditorHandle {
  /** Validasi + simpan; `true` bila tersimpan (atau soal tersimpan tanpa perubahan). */
  save: () => Promise<boolean>;
  /** Ada perubahan yang belum disimpan (soal baru yang belum disentuh = tidak). */
  isDirty: () => boolean;
}

export interface QuestionEditorProps {
  /** Soal yang diubah; kosong untuk soal baru. */
  value?: TeacherQuestion;
  /** Nomor soal ini (1-based) dan jumlah soal, untuk judul "Soal 3 dari 10". */
  number?: number;
  total?: number;
  /** Menyimpan; promise yang ditolak = gagal (error ditampilkan pemanggil). */
  onSubmit: (body: QuestionInputBody) => void | Promise<unknown>;
  submitting?: boolean;
  /** Error per field dari server (`body`, `options`, `options[1].body`, ...). */
  serverErrors?: Record<string, string>;
  /** ADR-07, dari `QuestionListResponse.max_options`. */
  maxOptions?: number;
  /** Room pernah aktif (FR-07): semua kontrol dinonaktifkan. */
  locked?: boolean;
  /** Unggah gambar lewat `POST /uploads/images`; kosong = unggahan dinonaktifkan. */
  upload?: (file: File) => Promise<ImageUploadResponse>;
  /** "Hapus soal" (atau buang soal baru yang belum disimpan). */
  onDelete?: () => void;
  /** Pindah soal; kosong = tombol nonaktif. */
  onPrev?: () => void;
  onNext?: () => void;
  /** Urutkan soal ini; kosong = tombol nonaktif. */
  onMoveUp?: () => void;
  onMoveDown?: () => void;
  onDirtyChange?: (dirty: boolean) => void;
  ref?: Ref<QuestionEditorHandle>;
  submitLabel?: string;
}

/** Default stabil supaya efek sinkronisasi error tidak memicu render berulang. */
const NO_ERRORS: Record<string, string> = {};

let counter = 0;
const nextId = () => `opt-${++counter}`;

function fromResponse(image: ImageUploadResponse, sizeLabel?: string): EditorImage {
  return {
    key: image.image_key,
    url: image.url,
    thumbUrl: image.thumb_url,
    sizeLabel: sizeLabel ?? `${image.width} × ${image.height} · ${formatBytes(image.bytes)}`,
  };
}

function imageFromQuestion(
  key: string | null | undefined,
  url: string | null | undefined,
  thumb: string | null | undefined,
): EditorImage | null {
  if (!key) return null;
  return { key, url: url ?? "", thumbUrl: thumb ?? url ?? "" };
}

function emptyOptions(): EditorOption[] {
  return [
    { localId: nextId(), body: "", image: null, isCorrect: true },
    { localId: nextId(), body: "", image: null, isCorrect: false },
  ];
}

const LETTERS = "ABCDE";

function payload(body: string, image: EditorImage | null, options: EditorOption[]) {
  return {
    body: body.trim(),
    image_key: image?.key ?? null,
    options: options.map((o) => ({
      body: o.body.trim() === "" ? null : o.body.trim(),
      image_key: o.image?.key ?? null,
      is_correct: o.isCorrect,
    })),
  } satisfies QuestionInputBody;
}

/**
 * Editor satu soal (desain 04; docs/DESIGN_SYSTEM.md 5 `QuestionEditor`):
 * teks + gambar soal lewat sheet unggah, 2–5 opsi (teks dan/atau gambar),
 * tepat satu kunci, hapus soal, pindah ke soal sebelumnya/berikutnya, urutkan,
 * terkunci. Form murni: pemanggil menangani mutasi.
 */
export function QuestionEditor({
  value,
  number,
  total,
  onSubmit,
  submitting = false,
  serverErrors = NO_ERRORS,
  maxOptions = 5,
  locked = false,
  upload,
  onDelete,
  onPrev,
  onNext,
  onMoveUp,
  onMoveDown,
  onDirtyChange,
  ref,
  submitLabel,
}: QuestionEditorProps) {
  const formId = useId();
  const bodyRef = useRef<HTMLTextAreaElement>(null);
  const [body, setBody] = useState(value?.body ?? "");
  const [image, setImage] = useState<EditorImage | null>(
    imageFromQuestion(value?.image_key, value?.image_url, value?.thumb_url),
  );
  const [options, setOptions] = useState<EditorOption[]>(() =>
    value
      ? value.options.map((o) => ({
          localId: nextId(),
          body: o.body ?? "",
          image: imageFromQuestion(o.image_key, o.image_url, o.thumb_url),
          isCorrect: o.is_correct,
        }))
      : emptyOptions(),
  );
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [sheet, setSheet] = useState<{ target: UploadTarget; optionId?: string } | null>(null);
  const [baseline, setBaseline] = useState<string | null>(null);

  useEffect(() => setErrors(serverErrors), [serverErrors]);

  const shown = useMemo(() => ({ ...serverErrors, ...errors }), [serverErrors, errors]);
  const disabled = locked || submitting;
  const current = JSON.stringify(payload(body, image, options));
  // Snapshot pertama setelah mount = keadaan tersimpan (editor di-key per soal).
  useEffect(() => setBaseline((b) => b ?? current), [current]);
  const dirty = baseline !== null && current !== baseline;

  useEffect(() => onDirtyChange?.(dirty), [dirty, onDirtyChange]);

  const clearError = (key: string) =>
    setErrors((e) => {
      if (!(key in e)) return e;
      const next = { ...e };
      delete next[key];
      return next;
    });

  const updateOption = (localId: string, patch: Partial<EditorOption>) =>
    setOptions((list) => list.map((o) => (o.localId === localId ? { ...o, ...patch } : o)));

  const setKey = (localId: string) => {
    setOptions((list) => list.map((o) => ({ ...o, isCorrect: o.localId === localId })));
    clearError("options");
  };

  const addOption = () => {
    if (options.length >= maxOptions) return;
    setOptions((list) => [...list, { localId: nextId(), body: "", image: null, isCorrect: false }]);
    clearError("options");
  };

  const removeOption = (localId: string) => {
    if (options.length <= MIN_OPTIONS) return;
    setOptions((list) => {
      const next = list.filter((o) => o.localId !== localId);
      if (!next.some((o) => o.isCorrect) && next[0]) next[0] = { ...next[0], isCorrect: true };
      return next;
    });
  };

  const validate = (): Record<string, string> => {
    const next: Record<string, string> = {};
    if (body.trim() === "") next.body = "Teks soal wajib diisi";
    if (options.length < MIN_OPTIONS || options.length > maxOptions) {
      next.options = `Soal harus punya ${MIN_OPTIONS}–${maxOptions} opsi jawaban`;
    }
    options.forEach((o, i) => {
      if (o.body.trim() === "" && !o.image) {
        next[`options[${i}].body`] = "Opsi harus berisi teks atau gambar";
      }
    });
    if (options.filter((o) => o.isCorrect).length !== 1) {
      next.options = "Tandai tepat satu kunci jawaban";
    }
    return next;
  };

  const save = async (): Promise<boolean> => {
    if (disabled) return false;
    // Soal tersimpan tanpa perubahan tidak perlu dikirim; soal baru selalu divalidasi.
    if (!dirty && value !== undefined) return true;
    const next = validate();
    setErrors(next);
    if (Object.keys(next).length > 0) {
      if (next.body) bodyRef.current?.focus();
      return false;
    }
    try {
      await onSubmit(payload(body, image, options));
      setBaseline(current);
      return true;
    } catch {
      return false;
    }
  };

  useImperativeHandle(ref, () => ({ save, isDirty: () => dirty }));

  const submit = (e: FormEvent) => {
    e.preventDefault();
    void save();
  };

  const applyImage = (img: ImageUploadResponse, sizeLabel: string) => {
    if (!sheet) return;
    const editorImage = fromResponse(img, sizeLabel);
    if (sheet.target.kind === "question") {
      setImage(editorImage);
      clearError("image_key");
    } else if (sheet.optionId) {
      const idx = options.findIndex((o) => o.localId === sheet.optionId);
      updateOption(sheet.optionId, { image: editorImage });
      clearError(`options[${idx}].body`);
      clearError(`options[${idx}].image_key`);
    }
  };

  const heading = number
    ? total && total >= number
      ? `Soal ${number} dari ${total}`
      : `Soal ${number}`
    : "Soal baru";

  return (
    <section
      aria-labelledby={`${formId}-title`}
      className="flex flex-col gap-5 rounded-lg border border-border bg-surface p-4 shadow-card sm:p-6"
    >
      <form onSubmit={submit} noValidate className="flex flex-col gap-5" aria-busy={submitting}>
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 id={`${formId}-title`} className="text-lg font-semibold text-text">
            {heading}
          </h2>
          {locked ? null : (
            <div className="flex flex-wrap items-center gap-1">
              <Button
                type="button"
                variant="ghost"
                size="icon"
                aria-label="Naikkan soal"
                disabled={submitting || !onMoveUp}
                onClick={onMoveUp}
              >
                <ArrowUp aria-hidden="true" />
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                aria-label="Turunkan soal"
                disabled={submitting || !onMoveDown}
                onClick={onMoveDown}
              >
                <ArrowDown aria-hidden="true" />
              </Button>
              {onDelete ? (
                <Button
                  type="button"
                  variant="ghost"
                  disabled={submitting}
                  className="text-danger-600 hover:text-danger-600"
                  onClick={onDelete}
                >
                  <Trash2 aria-hidden="true" />
                  Hapus soal
                </Button>
              ) : null}
            </div>
          )}
        </div>

        <div className="flex flex-col gap-1">
          <label htmlFor={`${formId}-body`} className="text-sm font-medium text-text">
            Teks soal
          </label>
          <textarea
            ref={bodyRef}
            id={`${formId}-body`}
            rows={3}
            value={body}
            maxLength={2000}
            disabled={disabled}
            placeholder="Tulis pertanyaan di sini"
            aria-invalid={shown.body ? true : undefined}
            aria-describedby={shown.body ? `${formId}-body-error` : undefined}
            onChange={(e) => {
              setBody(e.target.value);
              clearError("body");
            }}
            className={cn(
              "min-h-24 rounded-md border bg-surface px-3 py-2 text-lg font-medium text-text placeholder:font-normal placeholder:text-text-muted disabled:cursor-not-allowed disabled:bg-surface-muted disabled:opacity-70",
              shown.body ? "border-danger-600" : "border-border",
            )}
          />
          <div className="flex items-start justify-between gap-2">
            {shown.body ? (
              <p id={`${formId}-body-error`} role="alert" className="text-sm text-danger-600">
                {shown.body}
              </p>
            ) : (
              <span />
            )}
            <span className="shrink-0 text-xs tabular-nums text-text-muted">
              {body.length} / 2000
            </span>
          </div>
        </div>

        <div className="flex flex-col gap-1">
          <span className="text-sm font-medium text-text">Gambar soal (opsional)</span>
          {image ? (
            <div className="flex flex-wrap items-center gap-3 rounded-md border border-border p-3">
              {image.thumbUrl || image.url ? (
                <img
                  src={image.thumbUrl || image.url}
                  alt="Gambar soal"
                  className="h-20 w-32 shrink-0 rounded-sm bg-surface-muted object-contain"
                />
              ) : (
                <span className="flex h-20 w-32 items-center justify-center rounded-sm bg-surface-muted">
                  <ImageIcon className="size-5 text-text-muted" aria-hidden="true" />
                </span>
              )}
              <span className="min-w-0 flex-1 text-sm text-text-muted">
                {image.sizeLabel ?? "Gambar tersimpan"}
              </span>
              <span className="flex gap-1">
                <Button
                  type="button"
                  variant="secondary"
                  size="sm"
                  disabled={disabled || !upload}
                  onClick={() => setSheet({ target: { kind: "question" } })}
                >
                  Ganti gambar
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  disabled={disabled}
                  onClick={() => setImage(null)}
                >
                  <Trash2 aria-hidden="true" />
                  Hapus
                </Button>
              </span>
            </div>
          ) : (
            <button
              type="button"
              disabled={disabled || !upload}
              onClick={() => setSheet({ target: { kind: "question" } })}
              className="flex w-full flex-col items-center gap-1 rounded-md border-2 border-dashed border-border bg-surface-muted p-4 text-center text-sm text-text-muted hover:border-primary-300 disabled:cursor-not-allowed disabled:opacity-70"
            >
              <ImagePlus className="size-5" aria-hidden="true" />
              <b className="text-base text-text">Tambah gambar</b>
              <span>JPG, PNG, atau WebP. Gambar besar dikecilkan otomatis sebelum diunggah.</span>
            </button>
          )}
          {shown.image_key ? (
            <p role="alert" className="text-sm text-danger-600">
              {shown.image_key}
            </p>
          ) : null}
        </div>

        <fieldset className="flex flex-col gap-3" disabled={disabled}>
          <legend className="sr-only">Opsi jawaban</legend>
          <div className="flex flex-wrap items-baseline justify-between gap-2">
            <span aria-hidden="true" className="text-sm font-medium text-text">
              Opsi jawaban
            </span>
            <span className="text-xs text-text-muted">
              Pilih satu kunci jawaban · {MIN_OPTIONS}–{maxOptions} opsi
            </span>
          </div>
          {shown.options ? (
            <p role="alert" className="text-sm text-danger-600">
              {shown.options}
            </p>
          ) : null}
          <ol className="flex flex-col gap-2">
            {options.map((opt, i) => {
              const errKey = `options[${i}].body`;
              const letter = LETTERS[i] ?? String(i + 1);
              const err = shown[errKey] ?? shown[`options[${i}].image_key`];
              return (
                <li key={opt.localId} className="flex flex-col gap-1">
                  <div
                    className={cn(
                      "flex flex-wrap items-center gap-2 rounded-md border p-2",
                      opt.isCorrect ? "border-primary-600 bg-primary-50" : "border-border",
                    )}
                  >
                    <span
                      aria-hidden="true"
                      className={cn(
                        "flex size-8 shrink-0 items-center justify-center rounded-full text-sm font-semibold",
                        opt.isCorrect
                          ? "bg-primary-600 text-neutral-0"
                          : "bg-neutral-100 text-text",
                      )}
                    >
                      {letter}
                    </span>
                    {opt.image ? (
                      <span className="relative shrink-0">
                        {opt.image.thumbUrl || opt.image.url ? (
                          <img
                            src={opt.image.thumbUrl || opt.image.url}
                            alt={`Gambar opsi ${letter}`}
                            className="size-10 rounded-sm bg-surface-muted object-cover"
                          />
                        ) : (
                          <span
                            role="img"
                            aria-label={`Gambar opsi ${letter}`}
                            className="flex size-10 items-center justify-center rounded-sm bg-surface-muted"
                          >
                            <ImageIcon className="size-4 text-text-muted" aria-hidden="true" />
                          </span>
                        )}
                        <button
                          type="button"
                          aria-label={`Hapus gambar opsi ${letter}`}
                          onClick={() => updateOption(opt.localId, { image: null })}
                          className="absolute -right-2 -top-2 flex size-5 items-center justify-center rounded-full border border-border bg-surface text-text-muted hover:text-danger-600"
                        >
                          <X className="size-3" aria-hidden="true" />
                        </button>
                      </span>
                    ) : null}
                    <input
                      id={`${formId}-opt-${opt.localId}`}
                      type="text"
                      aria-label={`Opsi ${letter}`}
                      aria-invalid={err ? true : undefined}
                      value={opt.body}
                      maxLength={500}
                      placeholder="Teks opsi (boleh kosong bila ada gambar)"
                      onChange={(e) => {
                        updateOption(opt.localId, { body: e.target.value });
                        clearError(errKey);
                      }}
                      className={cn(
                        "h-10 min-w-0 flex-1 basis-48 rounded-md border bg-surface px-3 text-base text-text placeholder:text-text-muted disabled:cursor-not-allowed disabled:bg-surface-muted",
                        err ? "border-danger-600" : "border-border",
                      )}
                    />
                    <span className="ml-auto flex items-center gap-1">
                      <label className="flex h-10 cursor-pointer items-center gap-2 whitespace-nowrap px-1 text-sm font-medium text-text">
                        <input
                          type="radio"
                          name={`${formId}-key`}
                          checked={opt.isCorrect}
                          onChange={() => setKey(opt.localId)}
                          className="size-4 accent-primary-600"
                        />
                        {opt.isCorrect ? "Kunci jawaban" : "Jadikan kunci"}
                      </label>
                      <Button
                        type="button"
                        variant="ghost"
                        size="icon"
                        aria-label={
                          opt.image
                            ? `Ganti gambar opsi ${letter}`
                            : `Tambah gambar ke opsi ${letter}`
                        }
                        disabled={!upload}
                        className={cn(opt.image && "text-primary-700")}
                        onClick={() =>
                          setSheet({ target: { kind: "option", letter }, optionId: opt.localId })
                        }
                      >
                        <ImagePlus aria-hidden="true" />
                      </Button>
                      <Button
                        type="button"
                        variant="ghost"
                        size="icon"
                        aria-label={`Hapus opsi ${letter}`}
                        disabled={options.length <= MIN_OPTIONS}
                        onClick={() => removeOption(opt.localId)}
                      >
                        <Trash2 aria-hidden="true" />
                      </Button>
                    </span>
                  </div>
                  {err ? (
                    <p role="alert" className="pl-10 text-sm text-danger-600">
                      {err}
                    </p>
                  ) : null}
                </li>
              );
            })}
          </ol>
          <div>
            <Button
              type="button"
              variant="secondary"
              disabled={options.length >= maxOptions}
              onClick={addOption}
            >
              <Plus aria-hidden="true" />
              Tambah opsi (maksimal {maxOptions})
            </Button>
          </div>
        </fieldset>

        <hr className="border-border" />

        <div className="flex flex-col-reverse gap-2 sm:flex-row sm:items-center sm:justify-between">
          <div className="grid grid-cols-2 gap-2 sm:flex">
            <Button
              type="button"
              variant="secondary"
              disabled={submitting || !onPrev}
              onClick={onPrev}
            >
              Soal sebelumnya
            </Button>
            <Button
              type="button"
              variant="secondary"
              disabled={submitting || !onNext}
              onClick={onNext}
            >
              Soal berikutnya
            </Button>
          </div>
          <Button type="submit" loading={submitting} disabled={locked}>
            {submitting ? "Menyimpan…" : (submitLabel ?? "Simpan soal")}
          </Button>
        </div>
      </form>

      {upload && sheet ? (
        <ImageUploadSheet
          open
          onOpenChange={(open) => !open && setSheet(null)}
          target={sheet.target}
          upload={upload}
          onUse={applyImage}
        />
      ) : null}
    </section>
  );
}
