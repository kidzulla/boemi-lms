import { cn } from "@/lib/utils";

interface NameRow {
  full_name: string;
  nisn?: string | null;
  in_target_class: boolean;
}

/**
 * Nama + NISN; siswa luar kelas sasaran diberi catatan (ADR-06). Room tanpa
 * kelas sasaran tidak memberi catatan (backend menandai semua siswa
 * `in_target_class = false`).
 */
export function ParticipantName({
  row,
  hasTargets = true,
  showNisn = true,
}: {
  row: NameRow;
  hasTargets?: boolean;
  showNisn?: boolean;
}) {
  const outside = hasTargets && !row.in_target_class;
  const sub = [
    showNisn && row.nisn ? `NISN ${row.nisn}` : null,
    outside ? "di luar kelas sasaran" : null,
  ]
    .filter(Boolean)
    .join(" · ");
  return (
    <span className="flex flex-col gap-0.5">
      <span className="font-semibold text-text">{row.full_name}</span>
      {sub ? <span className="text-xs text-text-muted">{sub}</span> : null}
    </span>
  );
}

interface ViolationRow {
  violation_count: number;
  page_closed_count: number;
}

/**
 * Total pelanggaran fokus di tabel Rekap (tidak direset amnesti, FR-73) +
 * catatan tutup halaman (dicatat saja, keputusan PM S6). Warna: ada
 * pelanggaran = peringatan; mencapai batas room = bahaya.
 */
export function ViolationCell({
  row,
  dash = false,
  limit = 2,
}: {
  row: ViolationRow;
  dash?: boolean;
  /** Batas pelanggaran room (ADR-19). */
  limit?: number;
}) {
  const n = row.violation_count;
  return (
    <span className="flex flex-col items-end gap-0.5">
      <span
        className={cn(
          "tabular-nums",
          n >= limit
            ? "font-bold text-danger-600"
            : n >= 1
              ? "font-bold text-warning-600"
              : "text-text-muted",
        )}
      >
        {dash ? "–" : n}
      </span>
      {row.page_closed_count > 0 ? (
        <span className="text-xs text-text-muted">Tutup halaman ×{row.page_closed_count}</span>
      ) : null}
    </span>
  );
}

interface FocusRow extends ViolationRow {
  active_violation_count: number;
  amnesty_count: number;
  status: "not_started" | "in_progress" | "submitted";
  submit_reason?: string | null;
}

/**
 * Pelanggaran di tab Progres (S15, FR-71–FR-73): hitungan aktif terhadap
 * batas room ("3 dari 4"), keterangan saat tinggal satu atau sudah terkirim
 * otomatis, total + jumlah amnesti bila pernah diamnesti, dan catatan tutup
 * halaman. Total tidak pernah direset.
 */
export function FocusCountCell({ row, limit }: { row: FocusRow; limit: number }) {
  if (row.status === "not_started") {
    return <span className="text-text-muted">–</span>;
  }
  const active = row.active_violation_count;
  const reached = active >= limit;
  const last = !reached && active >= 1 && active + 1 >= limit;
  const note =
    row.status === "submitted" && row.submit_reason === "focus_violation"
      ? "Terkirim otomatis"
      : row.status === "in_progress" && last
        ? "Satu lagi, jawaban dikirim"
        : null;
  return (
    <span className="flex flex-col items-end gap-0.5">
      <span
        className={cn(
          "tabular-nums",
          reached || last
            ? "font-bold text-danger-600"
            : active >= 1
              ? "font-bold text-warning-600"
              : "text-text-muted",
        )}
      >
        {active} dari {limit}
      </span>
      {note ? <span className="text-xs text-text-muted">{note}</span> : null}
      {row.amnesty_count > 0 ? (
        <span className="text-xs text-text-muted">
          Total {row.violation_count} · Amnesti ×{row.amnesty_count}
        </span>
      ) : null}
      {row.page_closed_count > 0 ? (
        <span className="text-xs text-text-muted">Tutup halaman ×{row.page_closed_count}</span>
      ) : null}
    </span>
  );
}
