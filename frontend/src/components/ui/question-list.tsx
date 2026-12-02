import { Check, GripVertical, ImageIcon, Plus, TriangleAlert } from "lucide-react";
import { useEffect, useRef, useState, type DragEvent } from "react";

import type { TeacherQuestion } from "@/api/client";
import { keyLetter } from "@/lib/teacher/room-stats";
import { cn } from "@/lib/utils";
import { Button } from "./button";

/** Soal baru yang belum disimpan, dipilih di editor. */
export const NEW_QUESTION = "new";

export interface QuestionListProps {
  items: TeacherQuestion[];
  /** Soal yang sedang dibuka di editor; `NEW_QUESTION` untuk soal baru. */
  selectedId?: string | null;
  onSelect?: (id: string) => void;
  /** Room pernah aktif (FR-07): tanpa drag dan tanpa tambah soal. */
  locked?: boolean;
  /** Mutasi sedang berjalan: drag dinonaktifkan sementara. */
  busy?: boolean;
  /** Urutan baru (semua id) setelah drag. */
  onReorder?: (ids: string[]) => void;
  onAdd?: () => void;
  /** ADR-07, `QuestionListResponse.max_questions`. */
  maxQuestions?: number;
  /** Soal yang disorot dan digulir ke layar (dari daftar masalah aktivasi, S4). */
  highlightId?: string | null;
}

function moved(ids: string[], from: number, to: number): string[] {
  const next = [...ids];
  const [item] = next.splice(from, 1);
  if (item !== undefined) next.splice(to, 0, item);
  return next;
}

function KeyNote({ q }: { q: TeacherQuestion }) {
  const key = keyLetter(q);
  return key ? (
    <small className="inline-flex items-center gap-1 text-xs font-medium text-success-600">
      <Check className="size-3.5" aria-hidden="true" />
      Kunci {key}
    </small>
  ) : (
    <small className="inline-flex items-center gap-1 text-xs font-medium text-warning-600">
      <TriangleAlert className="size-3.5" aria-hidden="true" />
      Belum ada kunci
    </small>
  );
}

/**
 * Daftar soal di kiri editor (desain 04): nomor, teks terpotong, kunci;
 * soal terpilih disorot; urutkan dengan drag (tombol naik/turun ada di editor);
 * "Tambah soal" di bawah. Hanya desktop; HP memakai `QuestionNumberGrid`.
 */
export function QuestionList({
  items,
  selectedId = null,
  onSelect,
  locked = false,
  busy = false,
  onReorder,
  onAdd,
  maxQuestions = 100,
  highlightId = null,
}: QuestionListProps) {
  const [dragging, setDragging] = useState<string | null>(null);
  const [over, setOver] = useState<string | null>(null);
  const highlighted = useRef<HTMLLIElement | null>(null);
  useEffect(() => {
    highlighted.current?.scrollIntoView({ block: "center" });
  }, [highlightId]);
  const canReorder = !locked && !busy && Boolean(onReorder) && items.length > 1;
  const ids = items.map((q) => q.id);
  const atMax = items.length >= maxQuestions;

  const onDrop = (e: DragEvent<HTMLLIElement>, targetId: string) => {
    e.preventDefault();
    const from = ids.indexOf(dragging ?? "");
    const to = ids.indexOf(targetId);
    setDragging(null);
    setOver(null);
    if (from < 0 || to < 0 || from === to) return;
    onReorder?.(moved(ids, from, to));
  };

  return (
    <div className="flex flex-col overflow-hidden rounded-lg border border-border bg-surface shadow-card">
      <div className="flex items-center justify-between gap-2 border-b border-border px-4 py-3">
        <b className="text-sm font-semibold text-text">Soal</b>
        <span className="text-xs text-text-muted">
          {items.length} dari maks. {maxQuestions}
          {canReorder ? " · seret untuk mengurutkan" : ""}
        </span>
      </div>
      {items.length === 0 && selectedId !== NEW_QUESTION ? (
        <p className="px-4 py-6 text-center text-sm text-text-muted">Belum ada soal.</p>
      ) : null}
      <ol aria-label="Daftar soal" className="flex max-h-[70vh] flex-col overflow-y-auto">
        {items.map((q, i) => {
          const selected = q.id === selectedId;
          return (
            <li
              key={q.id}
              ref={q.id === highlightId ? highlighted : undefined}
              draggable={canReorder}
              onDragStart={(e) => {
                if (!canReorder) return;
                e.dataTransfer.effectAllowed = "move";
                setDragging(q.id);
              }}
              onDragOver={(e) => {
                if (!canReorder || !dragging) return;
                e.preventDefault();
                setOver(q.id);
              }}
              onDragLeave={() => setOver((v) => (v === q.id ? null : v))}
              onDrop={(e) => onDrop(e, q.id)}
              onDragEnd={() => {
                setDragging(null);
                setOver(null);
              }}
              className={cn(
                "border-b border-border last:border-b-0",
                over === q.id && dragging !== q.id && "bg-primary-50",
                dragging === q.id && "opacity-60",
                q.id === highlightId && "ring-2 ring-inset ring-warning-600",
              )}
            >
              <button
                type="button"
                aria-current={selected ? "true" : undefined}
                onClick={() => onSelect?.(q.id)}
                className={cn(
                  "flex w-full items-start gap-2 border-l-4 px-3 py-3 text-left transition-colors",
                  selected
                    ? "border-primary-600 bg-primary-50"
                    : "border-transparent hover:bg-surface-muted",
                )}
              >
                {canReorder ? (
                  <GripVertical
                    className="mt-0.5 size-4 shrink-0 cursor-grab text-text-muted"
                    aria-hidden="true"
                  />
                ) : null}
                <span
                  className={cn(
                    "flex size-6 shrink-0 items-center justify-center rounded-full text-xs font-semibold",
                    selected ? "bg-primary-600 text-neutral-0" : "bg-neutral-100 text-text",
                  )}
                >
                  {i + 1}
                </span>
                <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                  <span className="line-clamp-2 text-sm text-text">{q.body}</span>
                  <span className="flex items-center gap-2">
                    <KeyNote q={q} />
                    {q.image_key ? (
                      <ImageIcon className="size-3.5 text-text-muted" aria-label="Bergambar" />
                    ) : null}
                  </span>
                </span>
              </button>
            </li>
          );
        })}
        {selectedId === NEW_QUESTION ? (
          <li className="border-t border-border">
            <span
              aria-current="true"
              className="flex items-center gap-2 border-l-4 border-primary-600 bg-primary-50 px-3 py-3 text-sm font-medium text-primary-700"
            >
              <span className="flex size-6 items-center justify-center rounded-full bg-primary-600 text-xs font-semibold text-neutral-0">
                {items.length + 1}
              </span>
              Soal baru, belum disimpan
            </span>
          </li>
        ) : null}
      </ol>
      {locked ? null : (
        <div className="border-t border-border p-3">
          <Button
            type="button"
            variant="secondary"
            className="w-full"
            disabled={atMax || busy || selectedId === NEW_QUESTION}
            title={atMax ? `Maksimal ${maxQuestions} soal per room` : undefined}
            onClick={onAdd}
          >
            <Plus aria-hidden="true" />
            Tambah soal
          </Button>
        </div>
      )}
    </div>
  );
}

export interface QuestionNumberGridProps {
  items: TeacherQuestion[];
  selectedId?: string | null;
  onSelect?: (id: string) => void;
  onAdd?: () => void;
  locked?: boolean;
  maxQuestions?: number;
}

/**
 * Navigasi soal di HP (desain 04 mobile): kotak nomor, tanda sudah ada kunci,
 * soal yang sedang dibuka, dan tombol "Tambah soal".
 */
export function QuestionNumberGrid({
  items,
  selectedId = null,
  onSelect,
  onAdd,
  locked = false,
  maxQuestions = 100,
}: QuestionNumberGridProps) {
  return (
    <div className="flex flex-col gap-3 rounded-lg border border-border bg-surface p-4 shadow-card">
      <div className="flex items-center justify-between gap-2">
        <b className="text-sm font-semibold text-text">
          Soal ({items.length} dari maks. {maxQuestions})
        </b>
        {locked ? null : (
          <Button
            type="button"
            variant="ghost"
            size="sm"
            disabled={items.length >= maxQuestions || selectedId === NEW_QUESTION}
            onClick={onAdd}
          >
            <Plus aria-hidden="true" />
            Tambah soal
          </Button>
        )}
      </div>
      <div role="group" aria-label="Nomor soal" className="grid grid-cols-6 gap-2">
        {items.map((q, i) => {
          const hasKey = keyLetter(q) !== null;
          const current = q.id === selectedId;
          return (
            <button
              key={q.id}
              type="button"
              aria-current={current ? "true" : undefined}
              aria-label={`Soal ${i + 1}${hasKey ? ", sudah ada kunci" : ", belum ada kunci"}`}
              onClick={() => onSelect?.(q.id)}
              className={cn(
                "flex h-11 items-center justify-center rounded-md border text-sm font-semibold",
                hasKey
                  ? "border-primary-600 bg-primary-600 text-neutral-0"
                  : "border-warning-600 bg-warning-50 text-warning-600",
                current && "ring-2 ring-primary-500 ring-offset-2 ring-offset-surface",
              )}
            >
              {i + 1}
            </button>
          );
        })}
      </div>
      <p className="flex flex-wrap gap-x-4 gap-y-1 text-xs text-text-muted">
        <span className="inline-flex items-center gap-1">
          <span aria-hidden="true" className="size-3 rounded-sm bg-primary-600" />
          Sudah ada kunci
        </span>
        <span className="inline-flex items-center gap-1">
          <span aria-hidden="true" className="size-3 rounded-sm border-2 border-primary-500" />
          Sedang dibuka
        </span>
      </p>
    </div>
  );
}
