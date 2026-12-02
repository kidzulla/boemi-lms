import type { AiUsagePeriod, AiUsageResponse, AiUsageRow } from "@/api/client";
import { Banner } from "@/components/ui/banner";
import { DataTable, type DataTableColumn } from "@/components/ui/data-table";
import { EmptyState } from "@/components/ui/empty-state";
import { FilterChips } from "@/components/ui/filter-chips";
import { StatCard } from "@/components/ui/stat-card";
import {
  COST_NOTE,
  PERIOD_OPTIONS,
  formatCost,
  formatCount,
  formatDay,
  monthlyLimitNotice,
  NO_PRICE_USAGE_NOTE,
  usageHasNoPrice,
} from "@/lib/admin/ai";

export interface AiUsagePanelProps {
  period: AiUsagePeriod;
  onPeriodChange: (period: AiUsagePeriod) => void;
  usage: AiUsageResponse | undefined;
  loading?: boolean;
  /** Data gagal dimuat. */
  failed?: boolean;
}

const COST_COLUMN_KEY = "cost";

const ALL_COLUMNS: DataTableColumn<AiUsageRow>[] = [
  { key: "teacher", header: "Guru", render: (row) => row.full_name },
  {
    key: "succeeded",
    header: "Berhasil",
    align: "right",
    width: "w-24",
    render: (row) => formatCount(row.succeeded),
  },
  {
    key: "failed",
    header: "Gagal",
    align: "right",
    width: "w-20",
    render: (row) => formatCount(row.failed),
  },
  {
    key: "blocked",
    header: "Diblokir relevansi",
    align: "right",
    width: "w-36",
    render: (row) => formatCount(row.blocked),
  },
  {
    key: "questions",
    header: "Soal dihasilkan",
    align: "right",
    width: "w-32",
    render: (row) => formatCount(row.questions),
  },
  {
    key: "tokens",
    header: "Token masuk / keluar",
    align: "right",
    width: "w-44",
    render: (row) => `${formatCount(row.input_tokens)} / ${formatCount(row.output_tokens)}`,
  },
  {
    key: COST_COLUMN_KEY,
    header: "Perkiraan biaya",
    align: "right",
    width: "w-40",
    render: (row) => formatCost(row),
  },
];

const TOKEN_ONLY_COLUMNS = ALL_COLUMNS.filter((column) => column.key !== COST_COLUMN_KEY);

/**
 * Tab Pemakaian (FR-84, FR-85, K9; docs/DESIGN_SYSTEM.md 5.4): periode, kartu
 * total, tabel per guru yang sudah diurutkan server (perkiraan biaya
 * menurun), dan peringatan batas token bulanan. Bila tidak ada informasi
 * harga untuk model yang dipakai, kartu dan kolom Perkiraan biaya tidak
 * tampil: hanya jumlah token.
 */
export function AiUsagePanel({
  period,
  onPeriodChange,
  usage,
  loading = false,
  failed = false,
}: AiUsagePanelProps) {
  const notice = usage ? monthlyLimitNotice(usage) : null;
  const totals = usage?.totals;
  const empty = usage !== undefined && usage.items.length === 0;
  const noPrice = totals !== undefined && usageHasNoPrice(totals);

  return (
    <div className="flex flex-col gap-4">
      <FilterChips
        label="Periode pemakaian"
        options={PERIOD_OPTIONS}
        value={period}
        onChange={onPeriodChange}
      />
      {usage ? (
        <p className="text-sm text-text-muted">
          {usage.from === usage.to
            ? formatDay(usage.from)
            : `${formatDay(usage.from)} sampai ${formatDay(usage.to)}`}
        </p>
      ) : null}

      {failed ? (
        <Banner variant="warning">Data pemakaian tidak bisa dimuat. Muat ulang halaman.</Banner>
      ) : null}
      {notice ? <Banner variant={notice.variant}>{notice.text}</Banner> : null}
      {noPrice ? <Banner variant="info">{NO_PRICE_USAGE_NOTE}</Banner> : null}

      <div
        className={
          noPrice ? "grid gap-4 sm:grid-cols-3" : "grid gap-4 sm:grid-cols-2 lg:grid-cols-4"
        }
      >
        <StatCard
          label="Permintaan berhasil"
          value={totals ? formatCount(totals.succeeded) : ""}
          caption={
            totals
              ? `${formatCount(totals.failed)} gagal · ${formatCount(totals.blocked)} diblokir relevansi`
              : undefined
          }
          loading={loading}
        />
        <StatCard
          label="Soal dihasilkan"
          value={totals ? formatCount(totals.questions) : ""}
          caption={usage ? `dari ${formatCount(usage.teachers)} guru` : undefined}
          loading={loading}
        />
        <StatCard
          label="Token masuk / keluar"
          value={
            totals
              ? `${formatCount(totals.input_tokens)} / ${formatCount(totals.output_tokens)}`
              : ""
          }
          caption="termasuk permintaan gagal"
          loading={loading}
        />
        {noPrice ? null : (
          <StatCard
            label="Perkiraan biaya"
            value={totals ? formatCost(totals) : ""}
            caption={COST_NOTE}
            loading={loading}
          />
        )}
      </div>

      {empty ? (
        <div className="rounded-lg bg-surface shadow-card">
          <EmptyState
            title="Belum ada pemakaian pada periode ini"
            description="Pemakaian muncul setelah guru membuat soal dengan AI dari editor soal room Draf. Coba pilih periode yang lebih panjang."
          />
        </div>
      ) : (
        <>
          <DataTable
            caption="Pemakaian Asisten AI per guru"
            columns={noPrice ? TOKEN_ONLY_COLUMNS : ALL_COLUMNS}
            rows={usage?.items ?? []}
            rowKey={(row) => row.teacher_id}
            loading={loading}
            minWidth="min-w-4xl"
          />
          <p className="text-sm text-text-muted">
            {noPrice
              ? "Hanya guru yang pernah mengirim permintaan pada periode ini yang tampil."
              : '"–" berarti tidak ada informasi harga untuk model yang dipakai; token tetap dihitung. Hanya guru yang pernah mengirim permintaan pada periode ini yang tampil.'}
          </p>
        </>
      )}
    </div>
  );
}
