import { ChevronLeft, ChevronRight } from "lucide-react";

import { Button } from "./button";

export interface PaginationProps {
  page: number;
  perPage: number;
  total: number;
  /** Kata benda setelah angka, mis. "guru aktif" → "Menampilkan 6 dari 42 guru aktif". */
  itemLabel: string;
  onPageChange: (page: number) => void;
}

/** Paginasi bawah tabel: teks cakupan + dua tombol ikon panah (docs/DESIGN_SYSTEM.md 5.1). */
export function Pagination({ page, perPage, total, itemLabel, onPageChange }: PaginationProps) {
  const start = total === 0 ? 0 : (page - 1) * perPage + 1;
  const end = Math.min(page * perPage, total);
  const shown = total === 0 ? 0 : end - start + 1;
  const lastPage = Math.max(1, Math.ceil(total / perPage));
  const hasPrev = page > 1;
  const hasNext = page < lastPage;

  return (
    <nav
      aria-label="Paginasi"
      className="flex items-center justify-between gap-4 px-1 py-2 text-sm text-text-muted"
    >
      <p>
        Menampilkan {shown} dari {total} {itemLabel}
      </p>
      <div className="flex items-center gap-1">
        <Button
          type="button"
          variant="secondary"
          size="icon"
          aria-label="Halaman sebelumnya"
          disabled={!hasPrev}
          onClick={() => onPageChange(page - 1)}
        >
          <ChevronLeft aria-hidden="true" />
        </Button>
        <Button
          type="button"
          variant="secondary"
          size="icon"
          aria-label="Halaman berikutnya"
          disabled={!hasNext}
          onClick={() => onPageChange(page + 1)}
        >
          <ChevronRight aria-hidden="true" />
        </Button>
      </div>
    </nav>
  );
}
