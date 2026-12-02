import { Check, Copy, Lock } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";

import type { RoomItem } from "@/api/client";
import { Button } from "@/components/ui/button";
import { copyText } from "@/components/ui/copy-field";
import { classNames, formatSchedule, roomLink, shuffleLabel } from "@/lib/teacher";
import { cn } from "@/lib/utils";

const COPIED_MS = 2000;

function CopyButton({
  label,
  copied,
  onCopy,
  ariaLabel,
}: {
  label: string;
  copied: boolean;
  onCopy: () => void;
  ariaLabel: string;
}) {
  return (
    <button
      type="button"
      aria-label={copied ? "Tersalin" : ariaLabel}
      onClick={onCopy}
      className={cn(
        "inline-flex h-10 shrink-0 items-center gap-2 rounded-md border px-3 text-sm font-medium transition-colors",
        copied
          ? "border-success-600/30 bg-success-50 text-success-600"
          : "border-border bg-surface text-text hover:bg-surface-muted",
      )}
    >
      {copied ? (
        <Check className="size-4" aria-hidden="true" />
      ) : (
        <Copy className="size-4" aria-hidden="true" />
      )}
      {copied ? "Tersalin" : label}
    </button>
  );
}

export interface RoomShareCardProps {
  room: Pick<RoomItem, "code" | "link" | "target_classes">;
  /** Origin untuk link penuh; default `window.location.origin`. */
  origin?: string;
  /** State awal tersalin (story). */
  initialCopied?: "id" | "link" | null;
}

/**
 * "Bagikan ke siswa" (desain 07): Room ID besar + Salin, link room + Salin
 * link, dan penjelasan bahwa siswa luar kelas sasaran tetap bisa masuk (ADR-06).
 */
export function RoomShareCard({ room, origin, initialCopied = null }: RoomShareCardProps) {
  const [copied, setCopied] = useState<"id" | "link" | null>(initialCopied);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const link = roomLink(room.link, origin);
  const shownLink = link.replace(/^https?:\/\//, "");

  const copy = async (which: "id" | "link") => {
    if (!(await copyText(which === "id" ? room.code : link))) return;
    setCopied(which);
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setCopied(null), COPIED_MS);
  };

  return (
    <section
      aria-labelledby="share-title"
      className="flex flex-col gap-3 rounded-lg border border-primary-100 bg-primary-50 p-4"
    >
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <h2 id="share-title" className="text-base font-semibold text-text">
          Bagikan ke siswa
        </h2>
        <span className="text-xs text-text-muted">
          {room.target_classes.length === 0
            ? "Tanpa kelas sasaran"
            : `Kelas sasaran ${classNames(room.target_classes)}`}
        </span>
      </div>
      <div className="flex items-center justify-between gap-3">
        <div className="flex min-w-0 flex-col gap-1">
          <span className="text-sm font-medium text-text-muted">Room ID</span>
          <span className="font-mono text-2xl font-semibold tracking-widest text-text">
            {room.code}
          </span>
        </div>
        <CopyButton
          label="Salin"
          ariaLabel="Salin Room ID"
          copied={copied === "id"}
          onCopy={() => void copy("id")}
        />
      </div>
      <hr className="border-primary-100" />
      <div className="flex items-center justify-between gap-3">
        <div className="flex min-w-0 flex-col gap-1">
          <span className="text-sm font-medium text-text-muted">Link room</span>
          <span className="truncate text-sm font-medium text-text" title={link}>
            {shownLink}
          </span>
        </div>
        <CopyButton
          label="Salin link"
          ariaLabel="Salin link room"
          copied={copied === "link"}
          onCopy={() => void copy("link")}
        />
      </div>
      <span aria-live="polite" className="sr-only">
        {copied === "id" ? "Room ID tersalin" : copied === "link" ? "Link room tersalin" : ""}
      </span>
      <p className="text-xs text-text-muted">
        Siswa memasukkan Room ID di kolom Kode Ruang Ujian pada dashboard, atau membuka link. Siswa
        di luar kelas sasaran tetap bisa masuk dan tercatat dengan kelasnya sendiri.
      </p>
    </section>
  );
}

export interface RoomDetailCardProps {
  room: Pick<
    RoomItem,
    | "start_label_at"
    | "end_label_at"
    | "duration_minutes"
    | "question_count"
    | "questions_editable"
    | "shuffle_questions"
    | "shuffle_options"
    | "max_focus_violations"
  >;
  /** Tombol "Naikkan batas" (room Aktif, FR-69); tanpa ini tombolnya tidak ada. */
  onRaiseFocusLimit?: () => void;
}

/** "Detail room" (desain 07): jadwal penanda, durasi, soal terkunci, pengacakan, mode fokus. */
export function RoomDetailCard({ room, onRaiseFocusLimit }: RoomDetailCardProps) {
  const rows: [string, ReactNode][] = [
    ["Jadwal (penanda)", formatSchedule(room.start_label_at, room.end_label_at)],
    ["Durasi", `${room.duration_minutes} menit per siswa`],
    [
      "Soal",
      <span className="inline-flex items-center gap-1">
        {room.questions_editable ? null : <Lock className="size-3.5" aria-hidden="true" />}
        {room.question_count} soal{room.questions_editable ? "" : ", terkunci"}
      </span>,
    ],
    ["Pengacakan", shuffleLabel(room)],
    ["Mode fokus", `Aktif · ${room.max_focus_violations}x pelanggaran = terkirim`],
  ];
  return (
    <section
      aria-labelledby="detail-title"
      className="flex flex-col gap-3 rounded-lg border border-border bg-surface p-4 shadow-card"
    >
      <h2 id="detail-title" className="text-base font-semibold text-text">
        Detail room
      </h2>
      <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
        {rows.map(([label, value]) => (
          <div key={label} className="contents">
            <dt className="text-text-muted">{label}</dt>
            <dd className="text-right font-medium text-text">{value}</dd>
          </div>
        ))}
      </dl>
      {onRaiseFocusLimit ? (
        <div className="flex justify-end">
          <Button type="button" variant="secondary" size="sm" onClick={onRaiseFocusLimit}>
            Naikkan batas
          </Button>
        </div>
      ) : null}
    </section>
  );
}
