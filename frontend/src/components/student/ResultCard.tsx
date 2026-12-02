import { Link } from "@tanstack/react-router";

import type { StudentHistoryDetail } from "@/api/client";
import { Button } from "@/components/ui/button";
import { HistoryStatusBadge } from "@/components/ui/status-badge";
import { formatDateTime } from "@/lib/student/format";

import { WAITING_RESULT_MESSAGE } from "./WaitingResultDialog";

export { WAITING_RESULT_MESSAGE };

export const NOT_TAKEN_MESSAGE =
  "Kamu tidak mengerjakan ujian ini. Hubungi gurumu jika perlu ujian susulan.";
export const NO_KEY_NOTE =
  "Kunci jawaban dan pembahasan tidak ditampilkan. Hubungi gurumu jika ada pertanyaan tentang nilai ini.";

export interface ResultCardProps {
  detail: StudentHistoryDetail;
}

const card = "rounded-lg border border-border bg-surface p-4 lg:p-6";

function Times({ rows }: { rows: [string, string][] }) {
  return (
    <dl
      className={`${card} grid grid-cols-[auto_minmax(0,1fr)] content-start gap-x-6 gap-y-3 lg:flex-1`}
    >
      {rows.map(([label, value]) => (
        <div key={label} className="contents">
          <dt className="text-sm text-text-muted">{label}</dt>
          <dd className="font-semibold tabular-nums text-text">{value}</dd>
        </div>
      ))}
    </dl>
  );
}

/**
 * Detail hasil (FR-38; desain DetailHasil): mapel · guru, nama ujian, badge,
 * nilai besar "dari 100" + bilah benar dari total, waktu mulai & kirim, dan
 * catatan tanpa kunci. Nilai hanya bila room Ditutup; status lain menampilkan
 * pesan standar (Lanjutkan bila attempt masih berjalan).
 */
export function ResultCard({ detail }: ResultCardProps) {
  const { result } = detail;
  return (
    <article className="flex flex-col gap-6" aria-labelledby="result-title">
      <header className="flex flex-col items-start gap-2">
        <p className="text-sm text-text-muted">
          {detail.subject.name} · {detail.teacher_name}
        </p>
        <h1 id="result-title" className="text-2xl font-bold text-text">
          {detail.title}
        </h1>
        <HistoryStatusBadge status={result.status} />
      </header>

      {result.status === "score_available" ? (
        <>
          <div className="flex flex-col gap-6 lg:flex-row">
            <section
              aria-label="Hasil"
              className={`${card} flex flex-col items-center gap-2 text-center lg:flex-1`}
            >
              <span className="text-sm font-semibold text-text-muted">Nilai</span>
              <span aria-label="Nilai" className="text-6xl font-semibold tabular-nums text-text">
                {result.score}
              </span>
              <span className="text-text-muted">dari 100</span>
              <div className="mt-2 flex w-full flex-col gap-1">
                <div
                  role="img"
                  aria-label={`${result.correct_count} dari ${result.total_questions} jawaban benar`}
                  className="h-2 overflow-hidden rounded-full bg-neutral-100"
                >
                  <div
                    className="h-full rounded-full bg-primary-600"
                    style={{
                      width: `${result.total_questions > 0 ? (result.correct_count / result.total_questions) * 100 : 0}%`,
                    }}
                  />
                </div>
                <span className="text-sm tabular-nums text-text">
                  {result.correct_count} dari {result.total_questions} soal benar
                </span>
              </div>
            </section>
            <Times
              rows={[
                ["Waktu mulai", formatDateTime(result.started_at)],
                ["Waktu kirim", formatDateTime(result.submitted_at)],
              ]}
            />
          </div>
          <p className="text-sm text-text-muted">{NO_KEY_NOTE}</p>
        </>
      ) : result.status === "waiting_result" ? (
        <>
          <section className={`${card} flex flex-col items-start gap-4`}>
            <p className="font-medium text-text" role="status">
              {WAITING_RESULT_MESSAGE}
            </p>
            {result.in_progress ? (
              <Button asChild size="lg" className="w-full lg:w-auto">
                <Link to="/siswa/ujian/$code" params={{ code: detail.code }}>
                  Lanjutkan
                </Link>
              </Button>
            ) : null}
          </section>
          <Times
            rows={[
              ["Waktu mulai", formatDateTime(result.started_at)],
              ...(result.submitted_at
                ? ([["Waktu kirim", formatDateTime(result.submitted_at)]] as [string, string][])
                : []),
            ]}
          />
        </>
      ) : (
        <section className={card}>
          <p className="text-text" role="status">
            {NOT_TAKEN_MESSAGE}
          </p>
        </section>
      )}
    </article>
  );
}
