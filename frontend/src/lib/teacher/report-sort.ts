import type { ParticipantStatus } from "@/api/client";

export type ReportSortKey = "name" | "class" | "status" | "score";

export interface ReportSort {
  key: ReportSortKey;
  direction: "asc" | "desc";
}

interface SortableRow {
  full_name: string;
  class?: { name: string } | null;
  status: ParticipantStatus;
  score?: number | null;
}

/** Yang sedang mengerjakan paling atas di tab Progres. */
const STATUS_RANK: Record<ParticipantStatus, number> = {
  in_progress: 0,
  not_started: 1,
  submitted: 2,
};

const collator = new Intl.Collator("id-ID", { numeric: true, sensitivity: "base" });

/**
 * Urut tabel progres/nilai di klien (semua baris datang dalam satu respons).
 * Baris tanpa nilai selalu di bawah, apa pun arahnya; seri diurutkan nama.
 */
export function sortParticipants<T extends SortableRow>(rows: readonly T[], sort: ReportSort): T[] {
  const dir = sort.direction === "asc" ? 1 : -1;
  const byName = (a: T, b: T) => collator.compare(a.full_name, b.full_name);
  return [...rows].sort((a, b) => {
    switch (sort.key) {
      case "score": {
        const sa = a.score ?? null;
        const sb = b.score ?? null;
        if (sa === null && sb === null) return byName(a, b);
        if (sa === null) return 1;
        if (sb === null) return -1;
        return (sa - sb) * dir || byName(a, b);
      }
      case "class":
        return collator.compare(a.class?.name ?? "", b.class?.name ?? "") * dir || byName(a, b);
      case "status":
        return (STATUS_RANK[a.status] - STATUS_RANK[b.status]) * dir || byName(a, b);
      case "name":
        return byName(a, b) * dir;
    }
  });
}
