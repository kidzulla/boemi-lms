import { Lock } from "lucide-react";
import type { ReactNode } from "react";

/** docs/DESIGN_SYSTEM.md 7: sesi diambil alih tab/perangkat lain. */
export const SESSION_TAKEN_OVER_TITLE = "Ujian dibuka di tempat lain";

export interface ExamLockedScreenProps {
  /** Judul layar; default microcopy sesi diambil alih (docs/DESIGN_SYSTEM.md 7). */
  title?: string;
  description?: ReactNode;
  /** Baris kecil di bawah pesan, mis. "Nama ujian · Room ID K7M4QX". */
  meta?: ReactNode;
  /** Aksi: di HP menempel di bawah layar, di desktop di bawah pesan. */
  action?: ReactNode;
}

/**
 * Layar terkunci penuh (docs/DESIGN_SYSTEM.md 6, PRD 8.3): sesi diambil alih
 * tab/perangkat lain. Tidak ada soal yang tampil; timer tetap satu di server.
 */
export function ExamLockedScreen({
  title = SESSION_TAKEN_OVER_TITLE,
  description = "Halaman ini dikunci karena ujianmu dibuka di tab atau perangkat lain. Lanjutkan di sana. Waktu tetap berjalan.",
  meta,
  action,
}: ExamLockedScreenProps) {
  return (
    <main
      role="alert"
      aria-live="assertive"
      className="flex min-h-dvh flex-col bg-surface-muted text-center lg:justify-center"
    >
      <div className="mx-auto flex w-full max-w-xl flex-1 flex-col items-center justify-center gap-4 px-6 py-12 lg:flex-none lg:px-8">
        <span
          aria-hidden="true"
          className="flex size-14 items-center justify-center rounded-full bg-danger-50 text-danger-600"
        >
          <Lock className="size-6" />
        </span>
        <h1 className="text-xl font-bold text-text lg:text-2xl">{title}</h1>
        {description ? <p className="text-base text-text-muted">{description}</p> : null}
        {meta ? <p className="text-sm text-text-muted">{meta}</p> : null}
      </div>
      {action ? (
        <div className="flex flex-col gap-2 p-4 lg:mx-auto lg:w-full lg:max-w-xs lg:pt-0">
          {action}
        </div>
      ) : null}
    </main>
  );
}

/** Ekspor default untuk `React.lazy` di halaman ujian (anggaran ukuran, docs/TRD.md 8). */
export default ExamLockedScreen;
