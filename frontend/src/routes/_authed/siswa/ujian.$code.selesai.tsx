import { useQuery } from "@tanstack/react-query";
import { Link, createFileRoute } from "@tanstack/react-router";
import { Check } from "lucide-react";

import type { SubmitReason } from "@/api/client";
import { Button } from "@/components/ui/button";
import { usePageTitle } from "@/lib/branding/BrandingProvider";
import {
  SUBMIT_REASON_LABEL,
  formatDateTime,
  historyQueryOptions,
  isSubmitReason,
} from "@/lib/student";

export const Route = createFileRoute("/_authed/siswa/ujian/$code/selesai")({
  validateSearch: (search: Record<string, unknown>): { reason?: SubmitReason } => ({
    reason: isSubmitReason(search.reason) ? search.reason : undefined,
  }),
  component: FinishedPage,
});

const AFTER_SUBMIT = "Nilai akan tampil setelah guru menutup ujian.";

/** PRD 8.3: guru menutup room saat siswa masih mengerjakan; nilai sudah tersedia di riwayat (FR-30). */
export const ROOM_CLOSED_TITLE = "Ujian telah ditutup oleh guru. Jawabanmu sudah dikirim.";

/** Pesan halaman selesai per cara submit (FR-27; docs/DESIGN_SYSTEM.md 7, desain Selesai). */
const FINISHED_MESSAGE: Record<SubmitReason, string> = {
  manual: `Jawaban terkirim. ${AFTER_SUBMIT}`,
  time_up: `Waktu habis, jawabanmu dikirim otomatis. ${AFTER_SUBMIT}`,
  focus_violation: `Kamu mencapai batas pelanggaran mode fokus, jadi jawabanmu langsung dikirim. ${AFTER_SUBMIT}`,
  room_closed: `${ROOM_CLOSED_TITLE} Lihat nilaimu di Riwayat Ujian.`,
};

/**
 * Ujian selesai (FR-27; desain Selesai): ikon centang, pesan sesuai cara
 * submit, lalu nama ujian, cara submit, dan waktu kirim dari Riwayat Ujian
 * (baris room ini). Tanpa menu; satu tombol kembali ke beranda.
 */
function FinishedPage() {
  const { code } = Route.useParams();
  const { reason } = Route.useSearch();
  // Selalu ambil ulang: riwayat di cache (beranda) dibuat sebelum jawaban dikirim.
  const history = useQuery({ ...historyQueryOptions(), staleTime: 0 });
  const item = history.data?.items.find((i) => i.code === code);
  const result = item?.result;
  const submittedAt =
    result && result.status !== "not_taken" ? (result.submitted_at ?? null) : null;
  const shownReason =
    reason ?? (result?.status === "score_available" ? result.submit_reason : undefined);
  usePageTitle(reason === "room_closed" ? "Ujian ditutup" : "Jawaban terkirim");

  const facts: [string, string][] = [];
  if (item) facts.push(["Ujian", item.title]);
  if (shownReason) facts.push(["Cara submit", SUBMIT_REASON_LABEL[shownReason]]);
  if (submittedAt) facts.push(["Waktu kirim", formatDateTime(submittedAt)]);

  return (
    <div className="flex min-h-dvh flex-col bg-surface-muted lg:justify-center">
      <main className="mx-auto flex w-full max-w-xl flex-1 flex-col items-center justify-center gap-6 px-4 py-12 lg:flex-none lg:px-8">
        <div className="flex flex-col items-center gap-3 text-center">
          <span
            aria-hidden="true"
            className="flex size-14 items-center justify-center rounded-full bg-primary-50 text-primary-700"
          >
            <Check className="size-6" />
          </span>
          <h1 className="text-2xl font-bold text-text">Ujian selesai</h1>
          <p role="status" className="text-text">
            {FINISHED_MESSAGE[reason ?? "manual"]}
          </p>
        </div>
        {facts.length > 0 ? (
          <dl className="grid w-full grid-cols-[auto_minmax(0,1fr)] gap-x-6 gap-y-3 rounded-lg border border-border bg-surface p-4 lg:p-6">
            {facts.map(([label, value]) => (
              <div key={label} className="contents">
                <dt className="text-sm text-text-muted">{label}</dt>
                <dd className="font-semibold tabular-nums text-text">{value}</dd>
              </div>
            ))}
          </dl>
        ) : null}
      </main>
      <div className="p-4 lg:mx-auto lg:pt-0">
        <Button asChild size="lg" className="w-full lg:w-auto">
          <Link to="/siswa">Kembali ke beranda</Link>
        </Button>
      </div>
    </div>
  );
}
