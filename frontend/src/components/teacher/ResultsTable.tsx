import { ArrowDownUp } from "lucide-react";
import { useEffect, useMemo, useState } from "react";

import type { ResultRow, RoomStatus } from "@/api/client";
import { Button } from "@/components/ui/button";
import { DataTable, type DataTableColumn } from "@/components/ui/data-table";
import { EmptyState } from "@/components/ui/empty-state";
import { FilterChips } from "@/components/ui/filter-chips";
import { Pagination } from "@/components/ui/pagination";
import { ParticipantStatusBadge } from "@/components/ui/status-badge";
import {
  TEACHER_SUBMIT_REASON_LABEL,
  formatScore,
  sortParticipants,
  type ReportSort,
} from "@/lib/teacher";
import { ParticipantName, ViolationCell } from "./participant-cells";

export const RESULTS_PER_PAGE = 20;

type Filter = "all" | "submitted" | "not_started";

export interface ResultsTableProps {
  rows: ResultRow[];
  roomStatus: RoomStatus;
  questionCount: number;
  /** Room punya kelas sasaran: siswa lain diberi catatan "di luar kelas sasaran". */
  hasTargets?: boolean;
  loading?: boolean;
  /** Batas pelanggaran fokus room (ADR-19). */
  maxFocusViolations?: number;
}

/** "9 dari 10"; "–" bila belum mengirim. */
// eslint-disable-next-line react-refresh/only-export-components
export function correctLabel(row: ResultRow, questionCount: number): string {
  return row.correct_count === null || row.correct_count === undefined
    ? "–"
    : `${row.correct_count} dari ${row.total_questions ?? questionCount}`;
}

function reasonLabel(row: ResultRow): string {
  return row.submit_reason ? TEACHER_SUBMIT_REASON_LABEL[row.submit_reason] : "–";
}

/**
 * Tab Nilai (desain 07 & 09; FR-32–FR-35). Room Aktif: nilai sementara
 * siswa yang sudah mengirim (nama, nilai, jumlah benar, cara submit). Room
 * Ditutup: filter Semua / Sudah mengirim / Tidak mengerjakan, urut nilai,
 * kolom lengkap seperti file rekap, 20 siswa per halaman. Kartu di HP.
 */
export function ResultsTable({
  rows,
  roomStatus,
  questionCount,
  hasTargets = true,
  loading = false,
  maxFocusViolations = 2,
}: ResultsTableProps) {
  const closed = roomStatus === "closed";
  const [sort, setSort] = useState<ReportSort>({ key: "score", direction: "desc" });
  const [filter, setFilter] = useState<Filter>("all");
  const [page, setPage] = useState(1);
  useEffect(() => setPage(1), [filter, sort]);

  const base = useMemo(
    () => (closed ? rows : rows.filter((r) => r.status === "submitted")),
    [rows, closed],
  );
  const submittedCount = rows.filter((r) => r.status === "submitted").length;
  const notTakenCount = rows.filter((r) => r.status !== "submitted").length;
  const filtered = useMemo(() => {
    if (filter === "submitted") return base.filter((r) => r.status === "submitted");
    if (filter === "not_started") return base.filter((r) => r.status !== "submitted");
    return base;
  }, [base, filter]);
  const sorted = useMemo(() => sortParticipants(filtered, sort), [filtered, sort]);
  const lastPage = Math.max(1, Math.ceil(sorted.length / RESULTS_PER_PAGE));
  const current = Math.min(page, lastPage);
  const pageRows = sorted.slice((current - 1) * RESULTS_PER_PAGE, current * RESULTS_PER_PAGE);
  const scoreDesc = sort.key !== "score" || sort.direction === "desc";

  const nameCol: DataTableColumn<ResultRow> = {
    key: "name",
    header: "Nama siswa",
    sortable: true,
    render: (r) => <ParticipantName row={r} hasTargets={hasTargets} showNisn={closed} />,
  };
  const scoreCol: DataTableColumn<ResultRow> = {
    key: "score",
    header: "Nilai",
    width: "w-24",
    sortable: true,
    align: "right",
    render: (r) => <span className="text-lg font-bold tabular-nums">{formatScore(r.score)}</span>,
  };
  const correctCol: DataTableColumn<ResultRow> = {
    key: "correct",
    header: "Jumlah benar",
    width: "w-28",
    align: "right",
    render: (r) => correctLabel(r, questionCount),
  };
  const reasonCol: DataTableColumn<ResultRow> = {
    key: "reason",
    header: "Cara submit",
    width: "w-32",
    render: (r) => (
      <span className={r.submit_reason ? undefined : "text-text-muted"}>{reasonLabel(r)}</span>
    ),
  };
  const columns: DataTableColumn<ResultRow>[] = closed
    ? [
        nameCol,
        {
          key: "class",
          header: "Kelas",
          width: "w-24",
          sortable: true,
          render: (r) => r.class?.name ?? "–",
        },
        scoreCol,
        correctCol,
        {
          key: "status",
          header: "Status",
          width: "w-40",
          sortable: true,
          render: (r) => <ParticipantStatusBadge status={r.status} roomClosed />,
        },
        reasonCol,
        {
          key: "violations",
          header: "Pelanggaran fokus",
          width: "w-32",
          align: "right",
          render: (r) => (
            <ViolationCell row={r} dash={r.status !== "submitted"} limit={maxFocusViolations} />
          ),
        },
        {
          key: "amnesty",
          header: "Amnesti",
          width: "w-24",
          align: "right",
          render: (r) => (
            <span className={r.amnesty_count > 0 ? "font-medium" : "text-text-muted"}>
              {r.amnesty_count > 0 ? `×${r.amnesty_count}` : "–"}
            </span>
          ),
        },
      ]
    : [nameCol, scoreCol, correctCol, reasonCol];

  const empty = (
    <EmptyState
      title={closed ? "Belum ada peserta" : "Belum ada yang mengirim"}
      description={
        closed
          ? "Belum ada siswa yang tercatat di room ini."
          : "Nilai muncul di sini begitu siswa mengirim jawaban."
      }
    />
  );

  return (
    <div className="flex flex-col gap-3">
      {closed ? (
        <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
          <FilterChips<Filter>
            label="Filter status"
            value={filter}
            onChange={setFilter}
            options={[
              { value: "all", label: `Semua (${rows.length})` },
              { value: "submitted", label: `Sudah mengirim (${submittedCount})` },
              { value: "not_started", label: `Tidak mengerjakan (${notTakenCount})` },
            ]}
          />
          <Button
            type="button"
            variant="secondary"
            onClick={() => setSort({ key: "score", direction: scoreDesc ? "asc" : "desc" })}
          >
            <ArrowDownUp aria-hidden="true" />
            {scoreDesc ? "Nilai tertinggi dulu" : "Nilai terendah dulu"}
          </Button>
        </div>
      ) : null}

      <div className="hidden md:block">
        <DataTable
          caption="Tabel nilai"
          columns={columns}
          rows={pageRows}
          rowKey={(r) => r.student_id}
          loading={loading}
          sort={sort}
          onSortChange={(s) => setSort(s as ReportSort)}
          empty={empty}
          minWidth="min-w-4xl"
        />
      </div>
      <div className="md:hidden">
        {loading ? (
          <p className="text-sm text-text-muted" aria-live="polite">
            Memuat nilai…
          </p>
        ) : pageRows.length === 0 ? (
          empty
        ) : (
          <ul aria-label="Tabel nilai" className="flex flex-col gap-2">
            {pageRows.map((r) => (
              <li
                key={r.student_id}
                className="flex flex-col gap-2 rounded-lg border border-border bg-surface p-3"
              >
                <span className="flex items-start justify-between gap-3">
                  <span className="flex min-w-0 flex-col">
                    <b className="font-semibold text-text">{r.full_name}</b>
                    <span className="text-xs text-text-muted">
                      {[
                        r.class?.name ?? "–",
                        reasonLabel(r),
                        `pelanggaran ${r.status === "submitted" ? r.violation_count : "–"}`,
                      ].join(" · ")}
                    </span>
                  </span>
                  <span className="text-2xl font-bold tabular-nums text-text">
                    {formatScore(r.score)}
                  </span>
                </span>
                <span className="flex items-center justify-between gap-3 border-t border-border pt-2 text-sm text-text-muted">
                  <ParticipantStatusBadge status={r.status} roomClosed={closed} />
                  <span>
                    Benar <b className="text-text">{correctLabel(r, questionCount)}</b>
                  </span>
                </span>
              </li>
            ))}
          </ul>
        )}
      </div>

      {sorted.length > RESULTS_PER_PAGE ? (
        <Pagination
          page={current}
          perPage={RESULTS_PER_PAGE}
          total={sorted.length}
          itemLabel="siswa"
          onPageChange={setPage}
        />
      ) : null}
    </div>
  );
}
