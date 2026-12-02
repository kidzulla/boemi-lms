import { Link } from "@tanstack/react-router";
import type { ReactNode } from "react";

import type { RoomItem } from "@/api/client";
import { Button } from "@/components/ui/button";
import { DataTable, type DataTableColumn } from "@/components/ui/data-table";
import { StatusBadge } from "@/components/ui/status-badge";
import { classNames, formatDate, formatScore } from "@/lib/teacher";
import { cn } from "@/lib/utils";

/** Tujuan baris per status (desain 02): Draf → Tulis Soal, Aktif → Pantau, Ditutup → Rekap. */
// eslint-disable-next-line react-refresh/only-export-components
export function roomDestination(room: Pick<RoomItem, "status">): {
  to: "/guru/room/$id/soal" | "/guru/room/$id";
  action: string;
} {
  if (room.status === "draft") return { to: "/guru/room/$id/soal", action: "Lanjutkan" };
  return { to: "/guru/room/$id", action: room.status === "active" ? "Pantau" : "Rekap" };
}

/** "27 dari 32 sudah mengirim" + persentase bar; `null` untuk Draf. */
// eslint-disable-next-line react-refresh/only-export-components
export function progressSummary(room: Pick<RoomItem, "status" | "progress" | "question_count">): {
  label: string;
  percent: number | null;
} {
  if (room.status === "draft") {
    return { label: `${room.question_count} soal · belum aktif`, percent: null };
  }
  const { submitted, participants } = room.progress;
  if (participants === 0) return { label: "Belum ada peserta", percent: 0 };
  return {
    label: `${submitted} dari ${participants} sudah mengirim`,
    percent: Math.min(100, Math.round((submitted / participants) * 100)),
  };
}

function roomDate(room: RoomItem): string {
  return formatDate(room.start_label_at) || formatDate(room.created_at);
}

/** Bar progres + keterangan (desain `ku-progress`). */
export function ProgressBar({ percent, label }: { percent: number; label: ReactNode }) {
  return (
    <div className="flex min-w-40 flex-col gap-1">
      <div
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={percent}
        aria-label="Progres pengiriman"
        className="h-2 w-full overflow-hidden rounded-full bg-neutral-100"
      >
        <div className="h-full rounded-full bg-primary-600" style={{ width: `${percent}%` }} />
      </div>
      <span className="text-xs text-text-muted">{label}</span>
    </div>
  );
}

function ProgressCell({ room }: { room: RoomItem }) {
  const p = progressSummary(room);
  if (p.percent === null) return <span className="text-xs text-text-muted">{p.label}</span>;
  return <ProgressBar percent={p.percent} label={p.label} />;
}

export interface RoomListProps {
  rooms: RoomItem[];
  loading?: boolean;
  empty: ReactNode;
}

/**
 * Daftar room guru (desain 02): tabel di desktop, kartu di HP. Nama ujian dan
 * tombol aksi membawa ke Tulis Soal (Draf), Pantau (Aktif), atau Rekap (Ditutup).
 */
export function RoomList({ rooms, loading = false, empty }: RoomListProps) {
  const columns: DataTableColumn<RoomItem>[] = [
    {
      key: "title",
      header: "Nama ujian",
      render: (r) => (
        <span className="flex flex-col gap-0.5">
          <Link
            to={roomDestination(r).to}
            params={{ id: r.id }}
            className="font-semibold text-text underline-offset-2 hover:text-primary-700 hover:underline"
          >
            {r.title}
          </Link>
          <span className="text-xs text-text-muted">
            Room ID <span className="font-mono">{r.code}</span> · {roomDate(r)}
          </span>
        </span>
      ),
    },
    { key: "subject", header: "Mata pelajaran", width: "w-32", render: (r) => r.subject.name },
    {
      key: "classes",
      header: "Kelas sasaran",
      width: "w-32",
      render: (r) => (
        <span className={cn(r.target_classes.length === 0 && "text-text-muted")}>
          {classNames(r.target_classes)}
        </span>
      ),
    },
    {
      key: "status",
      header: "Status",
      width: "w-28",
      render: (r) => <StatusBadge kind={r.status} />,
    },
    {
      key: "progress",
      header: "Progres",
      width: "w-40",
      render: (r) => <ProgressCell room={r} />,
    },
    {
      key: "average",
      header: "Rata-rata",
      width: "w-24",
      align: "right",
      render: (r) => (
        <span
          className={cn(
            r.status === "closed" && r.average_score != null
              ? "font-semibold text-text"
              : "text-text-muted",
          )}
        >
          {formatScore(r.average_score)}
        </span>
      ),
    },
  ];

  return (
    <>
      <div className="hidden md:block">
        <DataTable
          caption="Daftar room"
          columns={columns}
          rows={rooms}
          rowKey={(r) => r.id}
          loading={loading}
          empty={empty}
          minWidth="min-w-4xl"
          actionsWidth="w-28"
          actions={(r) => (
            <Button asChild variant="ghost" size="sm">
              <Link
                to={roomDestination(r).to}
                params={{ id: r.id }}
                aria-label={`${roomDestination(r).action} ${r.title}`}
              >
                {roomDestination(r).action}
              </Link>
            </Button>
          )}
        />
      </div>
      <div className="md:hidden">
        {loading ? (
          <p className="text-sm text-text-muted" aria-live="polite">
            Memuat room…
          </p>
        ) : rooms.length === 0 ? (
          empty
        ) : (
          <ul aria-label="Daftar room" className="flex flex-col gap-3">
            {rooms.map((r) => {
              const p = progressSummary(r);
              const classes =
                r.target_classes.length === 0
                  ? "tanpa kelas sasaran"
                  : classNames(r.target_classes);
              return (
                <li key={r.id}>
                  <Link
                    to={roomDestination(r).to}
                    params={{ id: r.id }}
                    className="flex flex-col gap-2 rounded-lg border border-border bg-surface p-4 shadow-card"
                  >
                    <span className="flex items-start justify-between gap-3">
                      <span className="font-semibold text-text">{r.title}</span>
                      <StatusBadge kind={r.status} />
                    </span>
                    <span className="text-xs text-text-muted">
                      {r.subject.name} · {classes} ·{" "}
                      {r.status === "draft" ? (
                        p.label
                      ) : r.status === "active" ? (
                        <>
                          Room ID <span className="font-mono">{r.code}</span>
                        </>
                      ) : (
                        roomDate(r)
                      )}
                    </span>
                    {r.status === "active" && p.percent !== null ? (
                      <ProgressBar percent={p.percent} label={p.label} />
                    ) : null}
                    {r.status === "closed" ? (
                      <span className="flex items-center justify-between gap-3 border-t border-border pt-2 text-xs text-text-muted">
                        <span>{p.label}</span>
                        <span>
                          Rata-rata{" "}
                          <b className="text-sm text-text">{formatScore(r.average_score)}</b>
                        </span>
                      </span>
                    ) : null}
                  </Link>
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </>
  );
}
