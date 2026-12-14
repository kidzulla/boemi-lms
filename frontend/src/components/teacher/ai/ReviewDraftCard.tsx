import { Check, ImageOff, Pencil, Plus, RotateCcw, Trash2, TriangleAlert } from "lucide-react";
import { useState } from "react";

import type { AiDraft } from "@/api/client";
import { Button } from "@/components/ui/button";
import { StatusBadge, type StatusKind } from "@/components/ui/status-badge";
import {
  AI_FIGURE_REMOVE,
  AI_FIGURE_WARNING,
  DRAFT_BODY_MAX,
  DRAFT_OPTIONS_MAX,
  DRAFT_OPTIONS_MIN,
  figureAlt,
  validateDraft,
  type DraftDecision,
} from "@/lib/teacher";
import { cn } from "@/lib/utils";

export interface ReviewDraftCardProps {
  /** Nomor urut di layar tinjauan, mulai 1. */
  number: number;
  draft: AiDraft;
  decision: DraftDecision;
  editing?: boolean;
  disabled?: boolean;
  /** Terima / batal terima (tombol toggle). */
  onToggleAccept: () => void;
  onEdit: () => void;
  onCancelEdit: () => void;
  /** Hasil mode Ubah yang sudah lolos validasi. */
  onApply: (draft: AiDraft) => void;
  onDiscard: () => void;
  onRestore: () => void;
  /** "Hapus gambar" (S20): soalnya tetap, gambarnya tidak ikut disimpan. */
  onRemoveImage?: () => void;
}

const BADGE: Record<DraftDecision, StatusKind> = {
  undecided: "draft_undecided",
  accepted: "draft_accepted",
  modified: "draft_modified",
  discarded: "draft_discarded",
};

const LETTERS = ["A", "B", "C", "D", "E"];
const TEXT = "whitespace-pre-wrap wrap-anywhere";
const INPUT =
  "w-full rounded-md border bg-surface px-3 py-2 text-base text-text placeholder:text-text-muted";

/**
 * Satu draf soal di layar "Tinjau draf soal" (frame 6A, 6B). State: belum
 * diputuskan, diterima, diubah, dibuang (dilipat, bisa dikembalikan), dan
 * mode Ubah dengan galat validasi. Teks dari AI selalu teks biasa dan tidak
 * dipotong; kunci ditandai warna semantik + ikon + teks "Kunci". Draf
 * bergambar (S20) menampilkan gambar soal dari server (WebP, bukan SVG dari
 * AI) dengan peringatan dan tombol Hapus gambar; opsi tidak pernah bergambar.
 */
export function ReviewDraftCard({
  number,
  draft,
  decision,
  editing = false,
  disabled = false,
  onToggleAccept,
  onEdit,
  onCancelEdit,
  onApply,
  onDiscard,
  onRestore,
  onRemoveImage,
}: ReviewDraftCardProps) {
  const headingId = `draft-${number}-title`;
  const accepted = decision === "accepted" || decision === "modified";

  if (decision === "discarded") {
    return (
      <article
        aria-labelledby={headingId}
        className="flex items-center justify-between gap-3 rounded-lg border border-border bg-surface-muted p-4"
      >
        <div className="flex min-w-0 flex-wrap items-center gap-2">
          <h2 id={headingId} className="text-sm font-semibold text-text-muted">
            Draf {number}
          </h2>
          <StatusBadge kind="draft_discarded" />
        </div>
        <Button type="button" variant="ghost" size="sm" disabled={disabled} onClick={onRestore}>
          <RotateCcw aria-hidden="true" />
          Kembalikan
        </Button>
      </article>
    );
  }

  return (
    <article
      aria-labelledby={headingId}
      className={cn(
        "flex flex-col gap-3 rounded-lg border bg-surface p-4 shadow-card",
        accepted ? "border-success-600/40" : "border-border",
      )}
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 id={headingId} className="text-base font-semibold text-text">
          Draf {number}
        </h2>
        <StatusBadge kind={editing ? "draft_editing" : BADGE[decision]} />
      </div>

      {editing ? (
        <DraftEditForm number={number} draft={draft} onCancel={onCancelEdit} onApply={onApply} />
      ) : (
        <>
          <p className={cn("text-base text-text", TEXT)}>{draft.body}</p>
          {draft.image_key ? (
            <DraftFigure
              number={number}
              draft={draft}
              disabled={disabled}
              onRemove={onRemoveImage}
            />
          ) : null}
          <ol className="flex flex-col gap-2" aria-label={`Pilihan jawaban draf ${number}`}>
            {draft.options.map((option, index) => (
              <li
                key={index}
                className={cn(
                  "flex items-start gap-2 rounded-md border p-3 text-sm",
                  option.is_correct
                    ? "border-success-600 bg-success-50 text-text"
                    : "border-border text-text",
                )}
              >
                <b className="shrink-0 font-semibold">{LETTERS[index] ?? index + 1}.</b>
                <span className={cn("min-w-0 flex-1", TEXT)}>{option.body}</span>
                {option.is_correct ? (
                  <span className="inline-flex shrink-0 items-center gap-1 font-medium text-success-600">
                    <Check className="size-4" aria-hidden="true" />
                    Kunci<span className="sr-only">, kunci jawaban</span>
                  </span>
                ) : null}
              </li>
            ))}
          </ol>
          <div className="grid grid-cols-3 gap-2 sm:flex sm:justify-end">
            <Button
              type="button"
              variant={accepted ? "primary" : "secondary"}
              aria-pressed={accepted}
              disabled={disabled}
              onClick={onToggleAccept}
            >
              <Check aria-hidden="true" />
              {accepted ? "Diterima" : "Terima"}
            </Button>
            <Button type="button" variant="secondary" disabled={disabled} onClick={onEdit}>
              <Pencil aria-hidden="true" />
              Ubah
            </Button>
            <Button type="button" variant="ghost" disabled={disabled} onClick={onDiscard}>
              <Trash2 aria-hidden="true" />
              Buang
            </Button>
          </div>
        </>
      )}
    </article>
  );
}

/**
 * Gambar soal pada draf: selalu dengan peringatan, karena pemeriksaan server
 * tidak bisa menilai benar-tidaknya isi gambar.
 */
function DraftFigure({
  number,
  draft,
  disabled = false,
  onRemove,
}: {
  number: number;
  draft: AiDraft;
  disabled?: boolean;
  onRemove?: () => void;
}) {
  return (
    <figure className="flex flex-col gap-2">
      {draft.image_url ? (
        <img
          src={draft.image_url}
          alt={figureAlt(number)}
          className="max-h-96 w-auto max-w-full self-start rounded-md border border-border bg-surface-muted object-contain"
        />
      ) : null}
      <figcaption className="flex flex-wrap items-center justify-between gap-2">
        <span className="flex min-w-0 items-start gap-2 text-sm text-warning-600">
          <TriangleAlert className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
          {AI_FIGURE_WARNING}
        </span>
        {onRemove ? (
          <Button type="button" variant="ghost" size="sm" disabled={disabled} onClick={onRemove}>
            <ImageOff aria-hidden="true" />
            {AI_FIGURE_REMOVE}
          </Button>
        ) : null}
      </figcaption>
    </figure>
  );
}

function DraftEditForm({
  number,
  draft,
  onCancel,
  onApply,
}: {
  number: number;
  draft: AiDraft;
  onCancel: () => void;
  onApply: (draft: AiDraft) => void;
}) {
  const [body, setBody] = useState(draft.body);
  const [options, setOptions] = useState(draft.options);
  const [errors, setErrors] = useState<Record<string, string>>({});
  const prefix = `draft-${number}`;

  const setOption = (index: number, text: string) =>
    setOptions((current) => current.map((o, i) => (i === index ? { ...o, body: text } : o)));
  const setKey = (index: number) =>
    setOptions((current) => current.map((o, i) => ({ ...o, is_correct: i === index })));

  const apply = () => {
    const next: AiDraft = {
      // The picture stays with the question while its text is edited.
      ...draft,
      body: body.trim(),
      options: options.map((option) => ({ ...option, body: option.body.trim() })),
    };
    const found = validateDraft(next);
    setErrors(found);
    if (Object.keys(found).length === 0) onApply(next);
  };

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-col gap-1">
        <label htmlFor={`${prefix}-body`} className="text-sm font-medium text-text">
          Teks soal
        </label>
        <textarea
          id={`${prefix}-body`}
          value={body}
          onChange={(event) => setBody(event.target.value)}
          aria-invalid={errors.body ? true : undefined}
          className={cn(INPUT, "min-h-28", errors.body ? "border-danger-600" : "border-border")}
        />
        <div className="flex items-start justify-between gap-2">
          {errors.body ? (
            <p role="alert" className="text-sm text-danger-600">
              {errors.body}
            </p>
          ) : (
            <span />
          )}
          <span className="shrink-0 text-xs tabular-nums text-text-muted">
            {[...body].length} / {DRAFT_BODY_MAX}
          </span>
        </div>
      </div>

      {draft.image_key ? <DraftFigure number={number} draft={draft} /> : null}

      <fieldset className="flex flex-col gap-2">
        <legend className="text-sm font-medium text-text">Pilihan jawaban</legend>
        {options.map((option, index) => {
          const error = errors[`options[${index}].body`];
          const letter = LETTERS[index] ?? String(index + 1);
          return (
            <div key={index} className="flex flex-col gap-1">
              <div className="flex items-start gap-2">
                <b className="mt-2 w-5 shrink-0 text-sm font-semibold text-text">{letter}.</b>
                <textarea
                  aria-label={`Opsi ${letter}`}
                  value={option.body}
                  onChange={(event) => setOption(index, event.target.value)}
                  aria-invalid={error ? true : undefined}
                  rows={2}
                  className={cn(
                    INPUT,
                    "min-w-0 flex-1",
                    error ? "border-danger-600" : "border-border",
                  )}
                />
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  aria-label={`Hapus opsi ${letter}`}
                  disabled={options.length <= DRAFT_OPTIONS_MIN}
                  onClick={() => setOptions((current) => current.filter((_, i) => i !== index))}
                >
                  <Trash2 aria-hidden="true" />
                </Button>
              </div>
              <label className="ml-7 inline-flex min-h-10 w-fit items-center gap-2 text-sm text-text">
                <input
                  type="radio"
                  name={`${prefix}-key`}
                  checked={option.is_correct}
                  onChange={() => setKey(index)}
                  className="size-4 accent-success-600"
                />
                {option.is_correct ? "Kunci jawaban" : "Jadikan kunci"}
              </label>
              {error ? (
                <p role="alert" className="ml-7 text-sm text-danger-600">
                  {error}
                </p>
              ) : null}
            </div>
          );
        })}
        {errors.options ? (
          <p role="alert" className="text-sm text-danger-600">
            {errors.options}
          </p>
        ) : null}
        <Button
          type="button"
          variant="ghost"
          size="sm"
          className="w-fit"
          disabled={options.length >= DRAFT_OPTIONS_MAX}
          onClick={() => setOptions((current) => [...current, { body: "", is_correct: false }])}
        >
          <Plus aria-hidden="true" />
          Tambah opsi
        </Button>
      </fieldset>

      <div className="flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
        <Button type="button" variant="secondary" onClick={onCancel}>
          Batal
        </Button>
        <Button type="button" onClick={apply}>
          Pakai perubahan
        </Button>
      </div>
    </div>
  );
}
