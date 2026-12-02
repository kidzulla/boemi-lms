import type { ReactNode } from "react";

import type { ResultsSummary as Summary } from "@/api/client";
import { StatCard } from "@/components/ui/stat-card";
import { formatScore } from "@/lib/teacher";

/** "27 dari 32" dengan "dari 32" lebih kecil (desain `ku-stat-value small`). */
export function OfValue({ value, of }: { value: number; of?: number | null }) {
  return (
    <>
      {value}
      {of === undefined || of === null ? null : (
        <small className="ml-1 text-base font-normal text-text-muted">dari {of}</small>
      )}
    </>
  );
}

export interface ResultsSummaryProps {
  summary?: Summary;
  loading?: boolean;
  /**
   * `closed` (desain 09): rata-rata, mengerjakan x dari y, tertinggi, terendah.
   * `active` (desain 07 tab Nilai): rata-rata sementara, tertinggi, terendah.
   */
  variant?: "closed" | "active";
  /** Mengerjakan dari kelas sasaran; default dari `summary`. */
  submitted?: number;
  participants?: number;
  /** "+1 siswa di luar kelas sasaran". */
  caption?: ReactNode;
}

/** Ringkasan rekap (FR-32): rata-rata, yang mengerjakan dari total, tertinggi, terendah. */
export function ResultsSummary({
  summary,
  loading = false,
  variant = "closed",
  submitted,
  participants,
  caption,
}: ResultsSummaryProps) {
  const show = loading || !summary;
  if (variant === "active") {
    return (
      <div className="grid grid-cols-3 gap-3">
        <StatCard
          label="Rata-rata sementara"
          loading={show}
          value={formatScore(summary?.average_score)}
        />
        <StatCard label="Tertinggi" loading={show} value={formatScore(summary?.highest_score)} />
        <StatCard label="Terendah" loading={show} value={formatScore(summary?.lowest_score)} />
      </div>
    );
  }
  return (
    <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
      <StatCard
        label="Rata-rata nilai"
        loading={show}
        value={<span className="text-4xl">{formatScore(summary?.average_score)}</span>}
      />
      <StatCard
        label="Mengerjakan"
        loading={show}
        value={
          summary ? (
            <OfValue
              value={submitted ?? summary.submitted}
              of={participants ?? summary.participants}
            />
          ) : (
            ""
          )
        }
        caption={caption}
      />
      <StatCard
        label="Nilai tertinggi"
        loading={show}
        value={formatScore(summary?.highest_score)}
      />
      <StatCard label="Nilai terendah" loading={show} value={formatScore(summary?.lowest_score)} />
    </div>
  );
}
