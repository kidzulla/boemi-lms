import {
  Archive,
  Circle,
  CircleDashed,
  Hourglass,
  Send,
  BadgeCheck,
  CheckCircle2,
  CircleOff,
  Clock,
  Lock,
  Pencil,
  Trash2,
  TriangleAlert,
  UserX,
} from "lucide-react";
import type { ReactNode } from "react";

import { cn } from "@/lib/utils";

import type { HistoryStatus, ParticipantStatus } from "@/api/client";

export type StatusKind =
  | "active"
  | "inactive"
  | "archived"
  | "warning"
  | "draft"
  | "closed"
  | "attention"
  | "last_chance"
  | "not_configured"
  | "problem"
  | "draft_undecided"
  | "draft_accepted"
  | "draft_modified"
  | "draft_discarded"
  | "draft_editing"
  | HistoryStatus
  | ParticipantStatus;

export interface StatusBadgeProps {
  kind: StatusKind;
  /** Teks khusus; default Aktif / Nonaktif / Diarsipkan. */
  children?: ReactNode;
  className?: string;
}

const KIND: Record<StatusKind, { label: string; className: string; icon: typeof CheckCircle2 }> = {
  active: {
    label: "Aktif",
    className: "bg-success-50 text-success-600",
    icon: CheckCircle2,
  },
  inactive: {
    label: "Nonaktif",
    className: "bg-neutral-100 text-neutral-700",
    icon: CircleOff,
  },
  archived: {
    label: "Diarsipkan",
    className: "bg-neutral-100 text-neutral-700",
    icon: Archive,
  },
  // Asisten AI (S16, docs/DESIGN_SYSTEM.md 5.4)
  not_configured: {
    label: "Belum dikonfigurasi",
    className: "bg-neutral-100 text-neutral-700",
    icon: CircleDashed,
  },
  problem: {
    label: "Bermasalah",
    className: "bg-warning-50 text-warning-600",
    icon: TriangleAlert,
  },
  // Tinjau draf soal AI (S19, docs/DESIGN_SYSTEM.md 5.5)
  draft_undecided: {
    label: "Belum diputuskan",
    className: "bg-neutral-100 text-neutral-700",
    icon: Circle,
  },
  draft_accepted: {
    label: "Diterima",
    className: "bg-success-50 text-success-600",
    icon: CheckCircle2,
  },
  draft_modified: {
    label: "Diubah",
    className: "bg-primary-50 text-primary-700",
    icon: Pencil,
  },
  draft_discarded: {
    label: "Dibuang",
    className: "bg-neutral-100 text-neutral-700",
    icon: Trash2,
  },
  draft_editing: {
    label: "Sedang diubah",
    className: "bg-primary-50 text-primary-700",
    icon: Pencil,
  },
  attention: {
    label: "Perlu ditegur",
    className: "bg-warning-50 text-warning-600",
    icon: TriangleAlert,
  },
  last_chance: {
    label: "Kesempatan terakhir",
    className: "bg-danger-50 text-danger-600",
    icon: TriangleAlert,
  },
  warning: {
    label: "Perlu perhatian",
    className: "bg-warning-50 text-warning-600",
    icon: TriangleAlert,
  },
  draft: {
    label: "Draf",
    className: "bg-neutral-100 text-neutral-700",
    icon: Pencil,
  },
  closed: {
    label: "Ditutup",
    className: "bg-neutral-100 text-neutral-700",
    icon: Lock,
  },
  waiting_result: {
    label: "Menunggu hasil",
    className: "bg-neutral-100 text-neutral-700",
    icon: Clock,
  },
  score_available: {
    label: "Nilai tersedia",
    className: "bg-success-50 text-success-600",
    icon: BadgeCheck,
  },
  not_taken: {
    label: "Tidak mengerjakan",
    className: "bg-warning-50 text-warning-600",
    icon: UserX,
  },
  not_started: {
    label: "Belum mulai",
    className: "bg-neutral-100 text-neutral-700",
    icon: Circle,
  },
  in_progress: {
    label: "Sedang mengerjakan",
    className: "bg-primary-50 text-primary-700",
    icon: Hourglass,
  },
  submitted: {
    label: "Sudah mengirim",
    className: "bg-success-50 text-success-600",
    icon: Send,
  },
};

/** Badge status riwayat siswa (FR-31): Menunggu hasil / Nilai tersedia / Tidak mengerjakan. */
export function HistoryStatusBadge({ status }: { status: HistoryStatus }) {
  return <StatusBadge kind={status} />;
}

/**
 * Badge status peserta di progres/rekap guru (FR-40): Belum mulai / Sedang
 * mengerjakan / Sudah mengirim; belum mulai di room Ditutup = Tidak mengerjakan.
 */
export function ParticipantStatusBadge({
  status,
  roomClosed = false,
}: {
  status: ParticipantStatus;
  roomClosed?: boolean;
}) {
  return <StatusBadge kind={status === "not_started" && roomClosed ? "not_taken" : status} />;
}

/** Badge status room (FR-05): Draf / Aktif / Ditutup. */
export function RoomStatusBadge({ status }: { status: "draft" | "active" | "closed" }) {
  return <StatusBadge kind={status} />;
}

/** Badge status dengan ikon + teks, tidak pernah warna saja (docs/DESIGN_SYSTEM.md 4). */
export function StatusBadge({ kind, children, className }: StatusBadgeProps) {
  const meta = KIND[kind];
  const Icon = meta.icon;
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1 whitespace-nowrap rounded-sm px-2 py-0.5 text-xs font-medium",
        meta.className,
        className,
      )}
    >
      <Icon className="size-3.5 shrink-0" aria-hidden="true" />
      {children ?? meta.label}
    </span>
  );
}
