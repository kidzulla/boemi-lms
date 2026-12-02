import { Link } from "@tanstack/react-router";
import { useState } from "react";

import type { StudentHistoryItem } from "@/api/client";
import { HistoryStatusBadge } from "@/components/ui/status-badge";
import { DESKTOP_QUERY, useMediaQuery } from "@/lib/hooks/use-media-query";
import { historyCaption, historyTakenDate } from "@/lib/student/format";
import { cn } from "@/lib/utils";

import { WaitingResultDialog } from "./WaitingResultDialog";

export interface HistoryListProps {
  items: StudentHistoryItem[];
  loading?: boolean;
  /** Paksa tata letak (story); bawaan: tabel di desktop ≥ 1024 px, daftar di HP. */
  layout?: "list" | "table";
}

/** Riwayat terfilter yang kosong (riwayat yang benar-benar kosong memakai `HistoryEmpty`). */
export const FILTERED_EMPTY_MESSAGE = "Tidak ada ujian dengan status ini.";

/** Nilai (FR-36): angka bila tersedia, "–" sebelum ditutup atau bila tidak mengerjakan. */
function Score({
  result,
  className,
}: {
  result: StudentHistoryItem["result"];
  className?: string;
}) {
  if (result.status === "score_available") {
    return (
      <span aria-label="Nilai" className={cn("font-bold tabular-nums text-text", className)}>
        {result.score}
      </span>
    );
  }
  return (
    <span
      aria-label={result.status === "waiting_result" ? "Nilai belum tersedia" : "Nilai belum ada"}
      className={cn("font-medium text-text-muted", className)}
    >
      –
    </span>
  );
}

/** Nama ujian: tautan ke detail (nilai tersedia), tombol dialog (menunggu), teks (tidak mengerjakan). */
function Title({
  item,
  onWaiting,
  className,
  children,
}: {
  item: StudentHistoryItem;
  onWaiting: (item: StudentHistoryItem) => void;
  className?: string;
  children: React.ReactNode;
}) {
  const status = item.result.status;
  if (status === "score_available") {
    return (
      <Link to="/siswa/riwayat/$roomId" params={{ roomId: item.room_id }} className={className}>
        {children}
      </Link>
    );
  }
  if (status === "waiting_result") {
    return (
      <button type="button" onClick={() => onWaiting(item)} className={cn("text-left", className)}>
        {children}
      </button>
    );
  }
  return <div className={className}>{children}</div>;
}

/**
 * Riwayat Ujian (FR-31, FR-36): di HP daftar baris dalam satu kartu, di
 * desktop tabel (Nama ujian, Mata pelajaran, Guru, Tanggal dikerjakan,
 * Status, Nilai). Nilai tersedia → detail hasil; Menunggu hasil → dialog
 * (dengan Lanjutkan bila attempt masih berjalan); Tidak mengerjakan → teks.
 */
export function HistoryList({ items, loading = false, layout }: HistoryListProps) {
  const desktop = useMediaQuery(DESKTOP_QUERY);
  const [waiting, setWaiting] = useState<StudentHistoryItem | null>(null);
  const asTable = (layout ?? (desktop ? "table" : "list")) === "table";

  if (loading) {
    return (
      <p className="py-6 text-sm text-text-muted" aria-busy="true" aria-live="polite">
        Memuat riwayat…
      </p>
    );
  }
  if (items.length === 0) {
    return (
      <p className="rounded-lg border border-border bg-surface p-4 text-text-muted">
        {FILTERED_EMPTY_MESSAGE}
      </p>
    );
  }

  return (
    <>
      {asTable ? (
        <div className="relative overflow-x-auto rounded-lg border border-border bg-surface">
          <table
            aria-label="Riwayat Ujian"
            className="w-full min-w-4xl table-fixed border-collapse text-left"
          >
            <colgroup>
              <col />
              <col className="w-40" />
              <col className="w-40" />
              <col className="w-32" />
              <col className="w-48" />
              <col className="w-24" />
            </colgroup>
            <thead className="whitespace-nowrap bg-neutral-100 text-sm text-text-muted">
              <tr>
                <th scope="col" className="px-4 py-2 font-semibold">
                  Nama ujian
                </th>
                <th scope="col" className="px-4 py-2 font-semibold">
                  Mata pelajaran
                </th>
                <th scope="col" className="px-4 py-2 font-semibold">
                  Guru
                </th>
                <th scope="col" className="px-4 py-2 font-semibold">
                  Tanggal dikerjakan
                </th>
                <th scope="col" className="px-4 py-2 font-semibold">
                  Status
                </th>
                <th scope="col" className="px-4 py-2 text-right font-semibold">
                  Nilai
                </th>
              </tr>
            </thead>
            <tbody>
              {items.map((item) => (
                <tr
                  key={item.room_id}
                  data-status={item.result.status}
                  className="border-t border-border"
                >
                  <td className="px-4 py-3">
                    <Title
                      item={item}
                      onWaiting={setWaiting}
                      className={cn(
                        "font-semibold text-text",
                        item.result.status !== "not_taken" && "underline underline-offset-4",
                      )}
                    >
                      {item.title}
                    </Title>
                  </td>
                  <td className="px-4 py-3">{item.subject.name}</td>
                  <td className="px-4 py-3">{item.teacher_name}</td>
                  <td className="whitespace-nowrap px-4 py-3 tabular-nums">
                    {historyTakenDate(item.result)}
                  </td>
                  <td className="px-4 py-3">
                    <HistoryStatusBadge status={item.result.status} />
                  </td>
                  <td className="px-4 py-3 text-right">
                    <Score result={item.result} />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : (
        <ul
          aria-label="Riwayat Ujian"
          className="divide-y divide-border overflow-hidden rounded-lg border border-border bg-surface"
        >
          {items.map((item) => (
            <li key={item.room_id} data-status={item.result.status}>
              <Title
                item={item}
                onWaiting={setWaiting}
                className={cn(
                  "flex w-full items-center gap-3 px-4 py-3",
                  item.result.status !== "not_taken" && "hover:bg-surface-muted",
                )}
              >
                <span className="flex min-w-0 flex-1 flex-col items-start gap-0.5">
                  <b className="font-semibold text-text">{item.title}</b>
                  <span className="text-sm text-text-muted">{historyCaption(item)}</span>
                  <HistoryStatusBadge status={item.result.status} />
                </span>
                <Score result={item.result} className="min-w-10 text-right text-2xl" />
              </Title>
            </li>
          ))}
        </ul>
      )}
      <WaitingResultDialog item={waiting} onClose={() => setWaiting(null)} />
    </>
  );
}
