import { Check, TriangleAlert } from "lucide-react";
import { useState } from "react";

import type { PreviewResponse } from "@/api/client";
import { Button } from "@/components/ui/button";
import { CountdownTimer } from "@/components/ui/countdown-timer";
import { ExamOptionCard } from "@/components/ui/exam-option-card";
import { QuestionNavigator } from "@/components/ui/question-navigator";
import { useBranding } from "@/lib/branding/BrandingProvider";
import { classNames, formatSchedule } from "@/lib/teacher";
import { cn } from "@/lib/utils";

const LETTERS = "ABCDE";

type PreviewRoom = PreviewResponse["room"];

function ExamBar({ children }: { children: React.ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-3 border-b border-border bg-surface px-4 py-3">
      {children}
    </div>
  );
}

function NotSaved({ className }: { className?: string }) {
  return (
    <span className={cn("items-center gap-1 text-sm text-text-muted", className)}>
      <Check className="size-4" aria-hidden="true" />
      Pratinjau, tidak disimpan
    </span>
  );
}

export interface PreviewOpeningProps {
  room: PreviewRoom;
  /** Nama guru di bawah Pembukaan (halaman siswa memakai `teacher_name`). */
  teacherName: string;
  onStart: () => void;
}

/**
 * Pratinjau halaman pembukaan (desain 05 tab 1), seperti `/siswa/ujian/:code`:
 * judul, mapel, kelas, jadwal, soal dan durasi, Pembukaan dari guru, aturan
 * ujian, tombol Mulai (berpindah ke pratinjau soal).
 */
export function PreviewOpening({ room, teacherName, onStart }: PreviewOpeningProps) {
  const branding = useBranding();
  const facts: [string, string][] = [
    ["Mata pelajaran", room.subject.name],
    ["Kelas", classNames(room.target_classes)],
    ["Jadwal", formatSchedule(room.start_label_at, room.end_label_at)],
    ["Soal dan durasi", `${room.question_count} soal · ${room.duration_minutes} menit`],
  ];
  return (
    <div className="overflow-hidden rounded-lg border border-border bg-surface-muted">
      <ExamBar>
        <b className="truncate text-base font-semibold text-text">{branding.name}</b>
        <NotSaved className="hidden md:inline-flex" />
      </ExamBar>
      <div className="flex justify-center px-4 pb-12 pt-8">
        <article className="flex w-full max-w-2xl flex-col gap-6">
          <div className="flex flex-col gap-2">
            <span className="text-sm text-text-muted">Halaman pembukaan</span>
            <h2 className="text-2xl font-semibold text-text">{room.title}</h2>
          </div>
          <dl className="grid grid-cols-2 gap-4 rounded-lg border border-border bg-surface p-4 sm:grid-cols-4">
            {facts.map(([label, value]) => (
              <div key={label} className="flex min-w-0 flex-col gap-0.5">
                <dt className="text-xs font-medium text-text-muted">{label}</dt>
                <dd className="font-semibold text-text">{value}</dd>
              </div>
            ))}
          </dl>
          {room.opening_text ? (
            <section aria-labelledby="preview-opening-title" className="flex flex-col gap-2">
              <h3 id="preview-opening-title" className="text-base font-semibold text-text">
                Pembukaan dari guru
              </h3>
              <p className="whitespace-pre-wrap text-lg text-text">{room.opening_text}</p>
              <span className="text-sm text-text-muted">{teacherName}</span>
            </section>
          ) : null}
          <div
            role="note"
            className="flex items-start gap-2 rounded-md border border-warning-600/30 bg-warning-50 p-3 text-sm"
          >
            <TriangleAlert className="mt-0.5 size-4 shrink-0 text-warning-600" aria-hidden="true" />
            <div className="flex flex-col gap-1">
              <b className="font-medium text-warning-600">Aturan ujian</b>
              <ul className="flex list-disc flex-col gap-1 pl-4 text-text">
                <li>Kamu hanya punya satu kali kesempatan.</li>
                <li>
                  Timer {room.duration_minutes} menit mulai berjalan saat kamu klik Mulai, dan tetap
                  berjalan walau koneksi putus.
                </li>
                <li>
                  Mode fokus aktif. Jika kamu meninggalkan halaman ujian, muncul peringatan. Jika
                  terjadi lagi, jawabanmu langsung dikirim.
                </li>
              </ul>
            </div>
          </div>
          <Button type="button" size="lg" className="w-full" onClick={onStart}>
            Mulai
          </Button>
        </article>
      </div>
    </div>
  );
}

export interface PreviewExamProps {
  preview: PreviewResponse;
  /** Indeks soal awal (story). */
  initialIndex?: number;
  /** "Kirim Jawaban" di pratinjau tidak mengirim apa pun. */
  onSubmitAttempt?: () => void;
}

/**
 * Pratinjau pengerjaan soal (desain 05 tab 2): bar ujian dengan timer diam,
 * kartu soal + opsi `ExamOptionCard`, Sebelumnya/Berikutnya, dan navigasi
 * nomor soal. Pilihan hanya di memori; tidak ada yang disimpan.
 */
export function PreviewExam({ preview, initialIndex = 0, onSubmitAttempt }: PreviewExamProps) {
  const { room, questions } = preview;
  const [index, setIndex] = useState(initialIndex);
  const [answers, setAnswers] = useState<Record<string, string>>({});
  const q = questions[index];
  const answered = new Set(
    questions.flatMap((item, i) => (answers[item.id] !== undefined ? [i] : [])),
  );

  return (
    <div className="overflow-hidden rounded-lg border border-border bg-surface-muted">
      <ExamBar>
        <div className="flex min-w-0 flex-col">
          <b className="truncate text-base font-semibold text-text">{room.title}</b>
          <span className="text-xs text-text-muted">
            {room.subject.name} · Soal {index + 1} dari {questions.length}
          </span>
        </div>
        <div className="flex items-center gap-3">
          <NotSaved className="hidden md:inline-flex" />
          <CountdownTimer remainingMs={room.duration_minutes * 60_000} />
        </div>
      </ExamBar>
      {q ? (
        <div className="grid gap-6 p-4 lg:grid-cols-[minmax(0,45rem)_16rem] lg:justify-center lg:p-6">
          <div className="flex flex-col gap-4">
            <article
              aria-labelledby={`pv-${q.id}`}
              className="flex flex-col gap-4 rounded-lg border border-border bg-surface p-4 shadow-card"
            >
              <div className="flex items-center justify-between gap-2">
                <span
                  id={`pv-${q.id}`}
                  className="rounded-sm bg-neutral-100 px-2 py-0.5 text-xs font-semibold text-text"
                >
                  Soal {q.number}
                </span>
                <span className="text-xs text-text-muted">Pilih satu jawaban</span>
              </div>
              <p className="whitespace-pre-wrap text-lg font-medium text-text">{q.body}</p>
              {q.image_url ? (
                <img
                  src={q.image_url}
                  alt={`Gambar soal ${q.number}`}
                  className="max-h-96 w-auto max-w-full self-start rounded-md bg-surface-muted object-contain"
                />
              ) : null}
              <div
                role="radiogroup"
                aria-label={`Opsi jawaban soal ${q.number}`}
                className="flex flex-col gap-3"
              >
                {q.options.map((o, i) => (
                  <ExamOptionCard
                    key={o.id}
                    letter={LETTERS[i] ?? String(i + 1)}
                    body={o.body}
                    imageUrl={o.image_url}
                    state={answers[q.id] === o.id ? "selected" : "idle"}
                    onSelect={() => setAnswers((a) => ({ ...a, [q.id]: o.id }))}
                  />
                ))}
              </div>
            </article>
            <div className="flex justify-between gap-2">
              <Button
                type="button"
                variant="secondary"
                disabled={index === 0}
                onClick={() => setIndex((i) => Math.max(0, i - 1))}
              >
                Sebelumnya
              </Button>
              <Button
                type="button"
                disabled={index >= questions.length - 1}
                onClick={() => setIndex((i) => Math.min(questions.length - 1, i + 1))}
              >
                Berikutnya
              </Button>
            </div>
          </div>
          <aside
            aria-label="Navigasi soal"
            className="flex flex-col gap-3 self-start rounded-lg border border-border bg-surface p-4"
          >
            <b className="text-sm font-semibold text-text">Navigasi soal</b>
            <QuestionNavigator
              total={questions.length}
              current={index}
              answered={answered}
              onSelect={setIndex}
            />
            <hr className="border-border" />
            <Button type="button" className="w-full" onClick={onSubmitAttempt}>
              Kirim Jawaban
            </Button>
          </aside>
        </div>
      ) : null}
    </div>
  );
}
