import { RefreshCw } from "lucide-react";
import { useEffect, useMemo, useState } from "react";

import type { ParticipantStatus, ProgressRow, RoomStatus } from "@/api/client";
import { Button } from "@/components/ui/button";
import { DataTable, type DataTableColumn } from "@/components/ui/data-table";
import { EmptyState } from "@/components/ui/empty-state";
import { FilterChips } from "@/components/ui/filter-chips";
import { Pagination } from "@/components/ui/pagination";
import { ParticipantStatusBadge } from "@/components/ui/status-badge";
import {
  TEACHER_SUBMIT_REASON_LABEL,
  formatRemaining,
  formatTime,
  sortParticipants,
  type ReportSort,
} from "@/lib/teacher";
import { FocusCountCell, ParticipantName } from "./participant-cells";

export const PROGRESS_PER_PAGE = 20;

type Filter = "all" | ParticipantStatus;

export interface ProgressTableProps {
  rows: ProgressRow[];
  roomStatus: RoomStatus;
  /** Room punya kelas sasaran: siswa lain diberi catatan "di luar kelas sasaran". */
  hasTargets?: boolean;
  loading?: boolean;
  /** Milidetik sejak data diambil, supaya sisa waktu terus menghitung mundur. */
  elapsedMs?: number;
  /** Waktu data terakhir diambil (epoch ms) untuk "Diperbarui 08.47". */
  updatedAt?: number;
  /** Polling 30 detik berjalan (room Aktif). */
  polling?: boolean;
  /** Batas pelanggaran fokus room (ADR-19). */
  maxFocusViolations?: number;
  /** Tombol Amnesti per siswa (FR-71, FR-72); tanpa ini kolom Aksi tidak ada. */
  onAmnesty?: (row: ProgressRow) => void;
  /** Baris yang baru diberi amnesti, disorot sebentar. */
  highlightedStudentId?: string | null;
}

function TimeCell({
  row,
  closed,
  elapsedMs,
}: {
  row: ProgressRow;
  closed: boolean;
  elapsedMs: number;
}) {
  if (row.status === "in_progress") {
    return (
      <span className="flex flex-col gap-0.5">
        <span className="font-mono font-medium">
          Sisa {formatRemaining(row.remaining_seconds, elapsedMs)}
        </span>
        {row.started_at ? (
          <span className="text-xs text-text-muted">Mulai {formatTime(row.started_at)}</span>
        ) : null}
      </span>
    );
  }
  if (row.status === "submitted") {
    return (
      <span className="flex flex-col gap-0.5">
        <span>Dikirim {formatTime(row.submitted_at)}</span>
        {row.submit_reason ? (
          <span className="text-xs text-text-muted">
            {TEACHER_SUBMIT_REASON_LABEL[row.submit_reason]}
          </span>
        ) : null}
      </span>
    );
  }
  return (
    <span className="flex flex-col gap-0.5">
      <span className="text-text-muted">–</span>
      {closed ? null : <span className="text-xs text-text-muted">Belum klik Mulai</span>}
    </span>
  );
}

/**
 * Tab Progres (desain 07; FR-40): filter status dengan jumlah, waktu
 * pembaruan, status tiap peserta, sisa waktu dari jam server atau waktu
 * kirim, pelanggaran fokus terhadap batas room, tombol Amnesti (S15), dan
 * catatan tutup halaman. Tabel di desktop,
 * kartu di HP, 20 siswa per halaman.
 */
export function ProgressTable({
  rows,
  roomStatus,
  hasTargets = true,
  loading = false,
  elapsedMs = 0,
  updatedAt,
  polling = false,
  maxFocusViolations = 2,
  onAmnesty,
  highlightedStudentId,
}: ProgressTableProps) {
  const [sort, setSort] = useState<ReportSort>({ key: "status", direction: "asc" });
  const [filter, setFilter] = useState<Filter>("all");
  const [page, setPage] = useState(1);
  useEffect(() => setPage(1), [filter, sort]);
  const closed = roomStatus === "closed";

  const count = (s: ParticipantStatus) => rows.filter((r) => r.status === s).length;
  const filtered = useMemo(
    () => (filter === "all" ? rows : rows.filter((r) => r.status === filter)),
    [rows, filter],
  );
  const sorted = useMemo(() => sortParticipants(filtered, sort), [filtered, sort]);
  const lastPage = Math.max(1, Math.ceil(sorted.length / PROGRESS_PER_PAGE));
  const current = Math.min(page, lastPage);
  const pageRows = sorted.slice((current - 1) * PROGRESS_PER_PAGE, current * PROGRESS_PER_PAGE);

  const columns: DataTableColumn<ProgressRow>[] = [
    {
      key: "name",
      header: "Nama siswa",
      sortable: true,
      render: (r) => <ParticipantName row={r} hasTargets={hasTargets} showNisn={false} />,
    },
    {
      key: "class",
      header: "Kelas",
      width: "w-24",
      sortable: true,
      render: (r) => r.class?.name ?? "–",
    },
    {
      key: "status",
      header: "Status",
      width: "w-48",
      sortable: true,
      render: (r) => <ParticipantStatusBadge status={r.status} roomClosed={closed} />,
    },
    {
      key: "time",
      header: "Sisa waktu / waktu kirim",
      width: "w-48",
      render: (r) => <TimeCell row={r} closed={closed} elapsedMs={elapsedMs} />,
    },
    {
      key: "violations",
      header: "Pelanggaran fokus",
      width: "w-48",
      align: "right",
      render: (r) => <FocusCountCell row={r} limit={maxFocusViolations} />,
    },
  ];
  const showActions = Boolean(onAmnesty) && !closed;
  const amnestyButton = (r: ProgressRow) =>
    r.can_amnesty ? (
      <Button
        type="button"
        variant="secondary"
        size="sm"
        aria-label={`Amnesti untuk ${r.full_name}`}
        onClick={() => onAmnesty?.(r)}
      >
        Amnesti
      </Button>
    ) : null;

  const empty = (
    <EmptyState
      title={filter === "all" ? "Belum ada peserta" : "Tidak ada siswa dengan status ini"}
      description={
        filter === "all"
          ? "Peserta muncul saat siswa kelas sasaran terdaftar atau saat siswa mulai mengerjakan."
          : undefined
      }
    />
  );

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <FilterChips<Filter>
          label="Filter status siswa"
          value={filter}
          onChange={setFilter}
          options={[
            { value: "all", label: `Semua (${rows.length})` },
            ...(closed
              ? []
              : [
                  {
                    value: "in_progress" as const,
                    label: `Sedang mengerjakan (${count("in_progress")})`,
                  },
                ]),
            { value: "submitted", label: `Sudah mengirim (${count("submitted")})` },
            {
              value: "not_started",
              label: `${closed ? "Tidak mengerjakan" : "Belum mulai"} (${count("not_started")})`,
            },
          ]}
        />
        {updatedAt ? (
          <p
            aria-live="polite"
            className="inline-flex items-center gap-1.5 text-sm text-text-muted"
          >
            <RefreshCw className="size-4" aria-hidden="true" />
            Diperbarui {formatTime(updatedAt)}
            {polling ? " · otomatis tiap 30 detik" : ""}
          </p>
        ) : null}
      </div>

      <div className="hidden md:block">
        <DataTable
          caption="Progres peserta"
          columns={columns}
          rows={pageRows}
          rowKey={(r) => r.student_id}
          loading={loading}
          sort={sort}
          onSortChange={(s) => setSort(s as ReportSort)}
          empty={empty}
          minWidth="min-w-4xl"
          highlightedRowKey={highlightedStudentId}
          actionsWidth="w-28"
          actions={
            showActions
              ? (r) => amnestyButton(r) ?? <span className="px-3 text-text-muted">–</span>
              : undefined
          }
        />
      </div>
      <div className="md:hidden">
        {loading ? (
          <p className="text-sm text-text-muted" aria-live="polite">
            Memuat progres…
          </p>
        ) : pageRows.length === 0 ? (
          empty
        ) : (
          <ul aria-label="Progres peserta" className="flex flex-col gap-2">
            {pageRows.map((r) => (
              <li
                key={r.student_id}
                className="flex flex-col gap-2 rounded-lg border border-border bg-surface p-3"
              >
                <span className="flex items-start justify-between gap-3">
                  <span className="flex min-w-0 flex-col">
                    <b className="font-semibold text-text">{r.full_name}</b>
                    <span className="text-xs text-text-muted">
                      {r.class?.name ?? "–"}
                      {hasTargets && !r.in_target_class ? " · di luar kelas sasaran" : ""}
                    </span>
                  </span>
                  <ParticipantStatusBadge status={r.status} roomClosed={closed} />
                </span>
                <span className="flex items-center justify-between gap-3 border-t border-border pt-2 text-sm">
                  <TimeCell row={r} closed={closed} elapsedMs={elapsedMs} />
                  <span className="text-text-muted">
                    Pelanggaran{" "}
                    <b className="text-text">
                      {r.active_violation_count} dari {maxFocusViolations}
                    </b>
                    {r.amnesty_count > 0 ? ` · Amnesti ×${r.amnesty_count}` : ""}
                  </span>
                </span>
                {showActions && r.can_amnesty ? (
                  <span className="flex justify-end">{amnestyButton(r)}</span>
                ) : null}
              </li>
            ))}
          </ul>
        )}
      </div>

      {sorted.length > PROGRESS_PER_PAGE ? (
        <Pagination
          page={current}
          perPage={PROGRESS_PER_PAGE}
          total={sorted.length}
          itemLabel="siswa"
          onPageChange={setPage}
        />
      ) : null}
    </div>
  );
}
