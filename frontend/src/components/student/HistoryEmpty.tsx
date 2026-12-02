import { FileText } from "lucide-react";

import { DESKTOP_QUERY, useMediaQuery } from "@/lib/hooks/use-media-query";

/** docs/DESIGN_SYSTEM.md 7: riwayat kosong. */
export const EMPTY_HISTORY_TITLE = "Belum ada riwayat ujian.";
export const EMPTY_HISTORY_DESCRIPTION = "Ujian yang kamu kerjakan akan tampil di sini.";

export interface HistoryEmptyProps {
  /** Paksa teks langkah 2 (story); bawaan mengikuti lebar layar. */
  layout?: "phone" | "desktop";
}

/**
 * Riwayat Ujian yang masih kosong (desain BerandaKosong): ikon, pesan
 * standar, dan tiga langkah mengikuti ujian pertama. Langkah 2 menyebut
 * tombol Masuk ruang ujian (HP) atau kolom Kode Ruang Ujian (desktop).
 */
export function HistoryEmpty({ layout }: HistoryEmptyProps) {
  const wide = useMediaQuery(DESKTOP_QUERY);
  const desktop = (layout ?? (wide ? "desktop" : "phone")) === "desktop";
  const steps = [
    "Minta Room ID atau link ujian dari gurumu.",
    desktop
      ? "Masukkan Room ID di kolom Kode Ruang Ujian, lalu tekan Masuk."
      : "Tekan Masuk ruang ujian, lalu masukkan Room ID.",
    "Baca aturan ujian, lalu tekan Mulai.",
  ];
  return (
    <div className="flex flex-col gap-4 rounded-lg border border-border bg-surface px-4 py-6 lg:flex-row lg:items-center lg:gap-8 lg:p-8">
      <div className="flex flex-col items-center gap-2 text-center lg:flex-1">
        <span
          aria-hidden="true"
          className="flex size-12 items-center justify-center rounded-full bg-neutral-100 text-text-muted"
        >
          <FileText className="size-6" />
        </span>
        <h3 className="font-semibold text-text">{EMPTY_HISTORY_TITLE}</h3>
        <p className="text-text-muted">{EMPTY_HISTORY_DESCRIPTION}</p>
      </div>
      <div className="flex flex-col gap-3 border-t border-border pt-4 lg:flex-1 lg:border-0 lg:pt-0">
        <h4 className="text-sm font-semibold text-text">Cara mengikuti ujian pertamamu</h4>
        <ol className="flex flex-col gap-3">
          {steps.map((step, i) => (
            <li key={i} className="flex items-start gap-3">
              <span
                aria-hidden="true"
                className="flex size-7 shrink-0 items-center justify-center rounded-full border-2 border-neutral-500 text-sm font-bold text-text-muted"
              >
                {i + 1}
              </span>
              <span className="pt-0.5 text-text">{step}</span>
            </li>
          ))}
        </ol>
      </div>
    </div>
  );
}
