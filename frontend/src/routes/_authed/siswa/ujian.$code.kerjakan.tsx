import { useQuery } from "@tanstack/react-query";
import { Link, createFileRoute, useNavigate } from "@tanstack/react-router";
import { ArrowLeft, ChevronLeft, ChevronRight, LayoutGrid } from "lucide-react";
import { Suspense, lazy, useCallback, useEffect, useMemo, useRef, useState } from "react";

import {
  ApiError,
  errorMessage,
  type ExamAttemptResponse,
  type ExamViolationResponse,
  type StudentQuestion,
  type SubmitReason,
  type ViolationKind,
} from "@/api/client";
import { Button } from "@/components/ui/button";
import { ConnectionBanner } from "@/components/ui/connection-banner";
import { CountdownTimer } from "@/components/ui/countdown-timer";
// Dialog ringan (<dialog> bawaan) supaya halaman ujian < 150 KB gzip (docs/TRD.md 8).
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  LiteConfirmDialog,
} from "@/components/ui/lite-dialog";
import { ExamOptionCard, type ExamOptionState } from "@/components/ui/exam-option-card";
import type { FocusWarningProps } from "@/components/ui/focus-warning";
import { QuestionNavigator } from "@/components/ui/question-navigator";
import { SaveIndicator } from "@/components/ui/save-indicator";
import { useToast } from "@/components/ui/toast";
import { usePageTitle } from "@/lib/branding/BrandingProvider";
import {
  AnswerQueue,
  ViolationQueue,
  attemptStateQueryOptions,
  createFocusGuard,
  remainingMs,
  reportViolationRequest,
  saveAnswerRequest,
  sendPageClosedBeacon,
  serverOffset,
  useStartAttempt,
  useSubmitAttempt,
  type QueueStatus,
  type QuestionSaveStatus,
} from "@/lib/student";
import { isAttemptSubmitted, isSessionTakenOver, roomErrorMessage } from "@/lib/student/errors";

export const Route = createFileRoute("/_authed/siswa/ujian/$code/kerjakan")({
  component: ExamPage,
});

const LETTERS = "ABCDE";
/** Muat ulang attempt selambat-lambatnya 1 menit sebelum URL gambar kedaluwarsa. */
const IMAGE_REFRESH_LEAD_MS = 60_000;

/**
 * Layar penuh minimal, dipakai selama (atau bila gagal) memuat
 * `ExamLockedScreen` dan sebagai cadangan `FocusWarning`. Soal tidak tampil
 * di belakangnya.
 */
function PlainNotice({ title, onClose }: { title: string; onClose?: () => void }) {
  return (
    <main role="alert" className="fixed inset-0 z-50 bg-surface p-4 text-center">
      <p className="text-xl font-bold text-text">{title}</p>
      {onClose ? (
        <Button type="button" size="lg" onClick={onClose}>
          Lanjutkan ujian
        </Button>
      ) : null}
    </main>
  );
}

const LockedFallback = () => <PlainNotice title="Ujian dibuka di tempat lain" />;

/** Cadangan bila `FocusWarning` gagal dimuat (koneksi putus tepat setelah halaman terbuka). */
const FocusWarningFallback = ({ open, onClose }: FocusWarningProps) =>
  open ? <PlainNotice title="Kamu meninggalkan halaman ujian." onClose={onClose} /> : null;

// Dimuat belakangan dan dipanaskan begitu ujian terbuka (lihat `ExamSession`):
// baru tampil setelah siswa meninggalkan halaman lebih dari 2 detik.
const loadFocusWarning = () => import("@/components/ui/focus-warning");
const FocusWarning = lazy(() =>
  loadFocusWarning().catch(() => ({ default: FocusWarningFallback })),
);

// Dimuat belakangan: hanya tampil saat sesi diambil alih, dan halaman ujian
// punya anggaran ukuran 150 KB gzip (docs/TRD.md 8).
const ExamLockedScreen = lazy(() =>
  import("@/components/ui/exam-locked-screen").catch(() => ({ default: LockedFallback })),
);

/**
 * Layar penuh tanpa menu (docs/TRD.md 17; tata letak docs/DESIGN_SYSTEM.md 6).
 * Mulai/lanjutkan attempt saat dibuka; `ALREADY_SUBMITTED` → halaman selesai.
 * `SESSION_TAKEN_OVER` (tab/perangkat lain mengambil alih) → layar terkunci;
 * "Lanjutkan di sini" memanggil `POST …/attempt` lagi = mengambil alih balik.
 */
function ExamPage() {
  const { code } = Route.useParams();
  const navigate = useNavigate();
  const { mutateAsync: startAttemptAsync, isPending: starting } = useStartAttempt();
  const [attempt, setAttempt] = useState<ExamAttemptResponse | null>(null);
  const [startError, setStartError] = useState<unknown>(null);
  const [locked, setLocked] = useState(false);
  usePageTitle(attempt ? attempt.room.title : "Mengerjakan ujian");

  // Setiap `POST …/attempt` menerbitkan sesi baru dan membatalkan yang lama
  // (SESSION_TAKEN_OVER), jadi dua panggilan yang berjalan bersamaan (mis.
  // efek ganda StrictMode) bisa membuat halaman ini memegang sesi basi.
  // Selama satu panggilan masih berjalan, panggilan berikutnya ikut hasilnya.
  const inFlight = useRef<Promise<ExamAttemptResponse> | null>(null);
  const startAttempt = useCallback(
    (
      roomCode: string,
      handlers: { onSuccess: (data: ExamAttemptResponse) => void; onError: (e: unknown) => void },
    ) => {
      if (!inFlight.current) {
        inFlight.current = startAttemptAsync(roomCode).finally(() => {
          inFlight.current = null;
        });
      }
      inFlight.current.then(handlers.onSuccess, handlers.onError);
    },
    [startAttemptAsync],
  );

  const goFinished = useCallback(
    (reason?: SubmitReason | null) =>
      void navigate({
        to: "/siswa/ujian/$code/selesai",
        params: { code },
        search: reason ? { reason } : {},
        replace: true,
      }),
    [navigate, code],
  );

  useEffect(() => {
    // Respons dari efek yang sudah dibersihkan (StrictMode/ganti kode) diabaikan
    // supaya `session_id` yang dipakai selalu dari panggilan terakhir.
    let stale = false;
    startAttempt(code, {
      onSuccess: (data) => {
        if (!stale) setAttempt(data);
      },
      onError: (error) => {
        if (stale) return;
        if (error instanceof ApiError && error.code === "ALREADY_SUBMITTED") goFinished(null);
        else setStartError(error);
      },
    });
    return () => {
      stale = true;
    };
  }, [code, startAttempt, goFinished]);

  /** Muat ulang URL gambar: soal & sesi baru, jawaban lokal tetap. */
  const refresh = useCallback(() => {
    startAttempt(code, {
      onSuccess: (fresh) =>
        setAttempt((prev) => (prev ? { ...fresh, answers: prev.answers } : fresh)),
      onError: (error) => {
        if (error instanceof ApiError && error.code === "ALREADY_SUBMITTED") {
          goFinished(error.submitReason);
        }
      },
    });
  }, [startAttempt, code, goFinished]);

  /** Ambil alih balik dari layar terkunci: sesi baru, sesi ujian dipasang ulang. */
  const takeOver = useCallback(() => {
    startAttempt(code, {
      onSuccess: (fresh) => {
        setAttempt(fresh);
        setLocked(false);
      },
      onError: (error) => {
        if (error instanceof ApiError && error.code === "ALREADY_SUBMITTED") {
          goFinished(error.submitReason);
        } else {
          setStartError(error);
        }
      },
    });
  }, [startAttempt, code, goFinished]);

  if (startError) {
    return (
      <main className="flex min-h-dvh flex-col items-center justify-center gap-4 p-4 text-center">
        <p className="text-lg font-semibold text-text">{roomErrorMessage(startError)}</p>
        <Button asChild variant="secondary">
          <Link to="/siswa">
            <ArrowLeft aria-hidden="true" />
            Kembali ke beranda
          </Link>
        </Button>
      </main>
    );
  }
  if (!attempt) {
    return (
      <main className="flex min-h-dvh items-center justify-center p-4">
        <p className="text-base text-text-muted" aria-live="polite">
          Menyiapkan ujian…
        </p>
      </main>
    );
  }
  if (locked) {
    return (
      <Suspense fallback={<LockedFallback />}>
        <ExamLockedScreen
          meta={
            <>
              {attempt.room.title} · Room ID <span className="font-mono">{attempt.room.code}</span>
            </>
          }
          action={
            <>
              <Button asChild variant="secondary" size="lg">
                <Link to="/siswa">Kembali ke beranda</Link>
              </Button>
              <Button type="button" variant="ghost" size="lg" loading={starting} onClick={takeOver}>
                Lanjutkan di sini
              </Button>
            </>
          }
        />
      </Suspense>
    );
  }
  return (
    <ExamSession
      // Dipasang ulang setiap sesi baru (ambil alih balik) supaya antrean dan
      // pendeteksi fokus memakai `session_id` terbaru.
      key={attempt.session_id}
      attempt={attempt}
      onRefresh={refresh}
      onFinished={goFinished}
      onLocked={() => setLocked(true)}
    />
  );
}

/** Hitung mundur per detik dari `deadline_at` dan selisih jam server (docs/TRD.md 6.8). */
function useRemaining(deadlineIso: string, offset: number): number {
  const [remaining, setRemaining] = useState(() => remainingMs(deadlineIso, offset));
  useEffect(() => {
    setRemaining(remainingMs(deadlineIso, offset));
    const id = setInterval(() => setRemaining(remainingMs(deadlineIso, offset)), 1000);
    return () => clearInterval(id);
  }, [deadlineIso, offset]);
  return remaining;
}

/** `navigator.onLine` + event online/offline (PRD 8.2). */
function useOnline(): boolean {
  const [online, setOnline] = useState(() =>
    typeof navigator === "undefined" ? true : navigator.onLine,
  );
  useEffect(() => {
    const up = () => setOnline(true);
    const down = () => setOnline(false);
    window.addEventListener("online", up);
    window.addEventListener("offline", down);
    return () => {
      window.removeEventListener("online", up);
      window.removeEventListener("offline", down);
    };
  }, []);
  return online;
}

interface ExamSessionProps {
  attempt: ExamAttemptResponse;
  onRefresh: () => void;
  onFinished: (reason?: SubmitReason | null) => void;
  /** Sesi ini bukan lagi yang aktif (`SESSION_TAKEN_OVER`). */
  onLocked: () => void;
}

function ExamSession({ attempt, onRefresh, onFinished, onLocked }: ExamSessionProps) {
  const { toast } = useToast();
  const submit = useSubmitAttempt();
  const online = useOnline();
  const questions = attempt.questions;
  const total = questions.length;

  const [index, setIndex] = useState(0);
  const [answers, setAnswers] = useState<Map<string, string>>(
    () => new Map(attempt.answers.map((a) => [a.question_id, a.option_id])),
  );
  const [questionStatus, setQuestionStatus] = useState<Map<string, QuestionSaveStatus>>(
    () => new Map(),
  );
  const [queueStatus, setQueueStatus] = useState<QueueStatus>("idle");
  const [offset, setOffset] = useState(() => serverOffset(attempt.server_now));
  const [navigatorOpen, setNavigatorOpen] = useState(false);
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [enlarged, setEnlarged] = useState<{ src: string; alt: string } | null>(null);
  const [timeUp, setTimeUp] = useState(false);
  // Mode fokus (docs/TRD.md 6.4, 6.13): hitungan lokal mengikuti hitungan
  // aktif server (total dikurangi amnesti) terhadap batas room; lanjut dengan
  // pelanggaran aktif langsung diperingatkan lagi.
  const initialActive = attempt.active_violation_count;
  const [violationCount, setViolationCount] = useState(initialActive);
  const violationRef = useRef(initialActive);
  const [focusLimit, setFocusLimit] = useState(attempt.room.max_focus_violations);
  const focusLimitRef = useRef(attempt.room.max_focus_violations);
  const [warningOpen, setWarningOpen] = useState(
    initialActive >= 1 && initialActive < attempt.room.max_focus_violations,
  );
  const [awaitingViolationSubmit, setAwaitingViolationSubmit] = useState(
    initialActive >= attempt.room.max_focus_violations,
  );
  // Amnesti dari guru (FR-70): pemberitahuan sekali saat `amnesty_count` naik.
  const amnestyRef = useRef(attempt.amnesty_count);

  // Sesi & id terbaru untuk antrean (berubah saat muat ulang gambar).
  const sessionRef = useRef(attempt.session_id);
  sessionRef.current = attempt.session_id;
  const finishedRef = useRef(onFinished);
  finishedRef.current = onFinished;
  const lockedRef = useRef(onLocked);
  lockedRef.current = onLocked;
  /** Semua error attempt yang menghentikan halaman ini: terkirim atau diambil alih. */
  const handleFatal = useCallback((error: unknown): boolean => {
    if (isAttemptSubmitted(error)) {
      finishedRef.current(error.submitReason);
      return true;
    }
    if (isSessionTakenOver(error)) {
      lockedRef.current();
      return true;
    }
    return false;
  }, []);

  const queueRef = useRef<AnswerQueue | null>(null);
  useEffect(() => {
    const queue = new AnswerQueue({
      attemptId: attempt.attempt_id,
      send: (questionId, optionId, clientSeq) =>
        saveAnswerRequest({
          attemptId: attempt.attempt_id,
          sessionId: sessionRef.current,
          questionId,
          optionId,
          clientSeq,
        }).then(() => undefined),
      onStatus: (status) => setQueueStatus(status),
      onQuestionStatus: (questionId, status) =>
        setQuestionStatus((prev) => new Map(prev).set(questionId, status)),
      isFatal: (error) => error instanceof ApiError && [403, 404, 409, 422].includes(error.status),
      onFatal: (error) => {
        if (!handleFatal(error)) toast({ variant: "error", title: errorMessage(error) });
      },
    });
    // Jawaban yang masih antre dari sesi sebelumnya menimpa yang tersimpan.
    const pending = queue.pendingAnswers();
    if (pending.size > 0) {
      setAnswers((prev) => {
        const next = new Map(prev);
        for (const [q, a] of pending) next.set(q, a.optionId);
        return next;
      });
      queue.flush();
    }
    queueRef.current = queue;
    return () => {
      queue.dispose();
      queueRef.current = null;
    };
    // `toast` stabil dari provider; attempt_id tetap selama komponen hidup.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [attempt.attempt_id, handleFatal]);

  // Antrean laporan pelanggaran: server yang menghitung; hasilnya menyinkronkan
  // hitungan lokal dan memutuskan submit `focus_violation`.
  const violationQueueRef = useRef<ViolationQueue | null>(null);
  useEffect(() => {
    const queue = new ViolationQueue({
      attemptId: attempt.attempt_id,
      send: (v) =>
        reportViolationRequest({
          attemptId: attempt.attempt_id,
          sessionId: sessionRef.current,
          kind: v.kind,
          occurredAt: v.occurredAt,
          durationMs: v.durationMs,
        }),
      onReported: (_v, result) => {
        const res = result as ExamViolationResponse;
        violationRef.current = res.active_violation_count;
        setViolationCount(res.active_violation_count);
        focusLimitRef.current = res.max_focus_violations;
        setFocusLimit(res.max_focus_violations);
        if (res.outcome === "submitted") {
          finishedRef.current(res.submit_reason);
        } else if (res.outcome === "warning") {
          setAwaitingViolationSubmit(false);
          setWarningOpen(true);
        }
      },
      isFatal: (error) => error instanceof ApiError && [403, 404, 409, 422].includes(error.status),
      onFatal: (error) => {
        if (!handleFatal(error)) toast({ variant: "error", title: errorMessage(error) });
      },
    });
    violationQueueRef.current = queue;
    return () => {
      queue.dispose();
      violationQueueRef.current = null;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [attempt.attempt_id, handleFatal]);

  // Sinkron timer tiap 60 detik; status terkirim → halaman selesai.
  const state = useQuery(attemptStateQueryOptions(attempt.attempt_id, attempt.session_id));
  useEffect(() => {
    if (!state.data) return;
    setOffset(serverOffset(state.data.server_now));
    const data = state.data;
    focusLimitRef.current = data.max_focus_violations;
    setFocusLimit(data.max_focus_violations);
    // Amnesti dari guru: hitungan server (0) menggantikan hitungan lokal.
    const amnestied = data.amnesty_count > amnestyRef.current;
    const active = amnestied
      ? data.active_violation_count
      : Math.max(violationRef.current, data.active_violation_count);
    violationRef.current = active;
    setViolationCount(active);
    if (amnestied) {
      amnestyRef.current = data.amnesty_count;
      setWarningOpen(false);
      setAwaitingViolationSubmit(false);
      toast({ title: "Gurumu menghapus hitungan pelanggaranmu. Hitungan mulai lagi dari 0." });
    }
    if (state.data.status === "submitted") finishedRef.current(state.data.submit_reason);
  }, [state.data, toast]);
  useEffect(() => {
    if (state.error) handleFatal(state.error);
  }, [state.error, handleFatal]);

  // Waktu habis di klien: server yang memutuskan (6.6), tanya `state` sampai terkirim.
  const remaining = useRemaining(attempt.deadline_at, offset);
  const { refetch: refetchState } = state;
  useEffect(() => {
    if (remaining > 0 || timeUp) return;
    setTimeUp(true);
    void refetchState();
    const id = setInterval(() => void refetchState(), 3000);
    return () => clearInterval(id);
  }, [remaining, timeUp, refetchState]);

  // Muat ulang attempt sebelum URL gambar kedaluwarsa (ujian > 15 menit).
  useEffect(() => {
    const dueMs = Date.parse(attempt.image_urls_expire_at) - (Date.now() + offset);
    if (!Number.isFinite(dueMs)) return;
    const id = setTimeout(onRefresh, Math.max(5_000, dueMs - IMAGE_REFRESH_LEAD_MS));
    return () => clearTimeout(id);
  }, [attempt.image_urls_expire_at, offset, onRefresh]);

  // Layar tetap menyala selama ujian berjalan (6.13): layar yang mati
  // sendiri tidak boleh terhitung sebagai pelanggaran.
  // Dimuat belakangan: tidak dibutuhkan untuk menampilkan soal, dan halaman
  // ujian punya anggaran ukuran 150 KB gzip (docs/TRD.md 8).
  useEffect(() => {
    if (timeUp) return;
    let stop = () => undefined as void;
    let gone = false;
    void loadFocusWarning().catch(() => undefined);
    void import("@/lib/student/wake-lock").then(({ keepScreenAwake }) => {
      stop = keepScreenAwake().dispose;
      if (gone) stop();
    });
    return () => {
      gone = true;
      stop();
    };
  }, [timeUp]);

  // Pendeteksi fokus (docs/TRD.md 6.4): hidup selama ujian berjalan di tab ini.
  const guardActive = !timeUp && !submit.isPending && !awaitingViolationSubmit;
  useEffect(() => {
    if (!guardActive) return;
    const guard = createFocusGuard({
      thresholdMs: attempt.focus_blur_threshold_ms,
      onViolation: (kind: ViolationKind, durationMs) => {
        const next = violationRef.current + 1;
        violationRef.current = next;
        setViolationCount(next);
        if (next >= focusLimitRef.current) setAwaitingViolationSubmit(true);
        else setWarningOpen(true);
        violationQueueRef.current?.report(kind, Math.round(durationMs));
      },
      onPageHide: () => sendPageClosedBeacon(attempt.attempt_id, sessionRef.current),
    });
    return guard.dispose;
  }, [guardActive, attempt.attempt_id, attempt.focus_blur_threshold_ms]);

  const answeredSet = useMemo(
    () => new Set(questions.map((q, i) => (answers.has(q.id) ? i : -1)).filter((i) => i >= 0)),
    [questions, answers],
  );
  const unanswered = total - answeredSet.size;
  const question: StudentQuestion | undefined = questions[index];
  const locked = timeUp || submit.isPending || awaitingViolationSubmit;

  const choose = (q: StudentQuestion, optionId: string) => {
    if (locked) return;
    setAnswers((prev) => new Map(prev).set(q.id, optionId));
    queueRef.current?.select(q.id, optionId);
  };

  const doSubmit = () => {
    queueRef.current?.flush();
    submit.mutate(
      { attemptId: attempt.attempt_id, sessionId: attempt.session_id },
      {
        onSuccess: (res) => onFinished(res.submit_reason),
        onError: (error) => {
          if (handleFatal(error)) return;
          setConfirmOpen(false);
          toast({ variant: "error", title: errorMessage(error) });
        },
      },
    );
  };

  const optionState = (q: StudentQuestion, optionId: string): ExamOptionState => {
    if (answers.get(q.id) !== optionId) return "idle";
    const s = questionStatus.get(q.id);
    if (s === "saving") return "saving";
    if (s === "failed") return "failed";
    return "selected";
  };

  const submitButton = (className: string) => (
    <Button
      type="button"
      size="lg"
      className={className}
      disabled={submit.isPending}
      onClick={() => {
        setNavigatorOpen(false);
        setConfirmOpen(true);
      }}
    >
      Kirim Jawaban
    </Button>
  );
  const prev = () => setIndex((i) => Math.max(0, i - 1));
  const next = () => setIndex((i) => Math.min(total - 1, i + 1));
  const isLast = index >= total - 1;
  const iconButton = "w-12 shrink-0 px-0 [&_svg]:size-5";

  return (
    <div className="flex min-h-dvh flex-col bg-surface-muted">
      <header className="sticky top-0 z-10 flex items-center justify-between gap-3 border-b border-border bg-surface px-4 py-2 lg:px-8 lg:py-3">
        <h1
          className="min-w-0 truncate text-base font-semibold text-text"
          title={attempt.room.title}
        >
          {attempt.room.title}
        </h1>
        <CountdownTimer remainingMs={remaining} className="shrink-0" />
      </header>

      <ConnectionBanner
        visible={!online || queueStatus === "failed"}
        onRetry={() => {
          queueRef.current?.flush();
          violationQueueRef.current?.flush();
        }}
      />
      {awaitingViolationSubmit ? (
        <p
          role="status"
          className="border-b border-warning-600 bg-warning-50 px-4 py-3 text-warning-600 lg:px-8"
        >
          Batas pelanggaran mode fokus tercapai: jawabanmu sedang dikirim.
        </p>
      ) : null}

      <div className="mx-auto flex w-full max-w-6xl flex-1 items-start gap-8 lg:px-8 lg:py-6">
        <main className="flex w-full min-w-0 max-w-3xl flex-1 flex-col gap-3 px-4 pb-6 pt-3 lg:p-0">
          <div className="flex items-center justify-between gap-3">
            <p className="text-sm font-semibold text-text" aria-live="polite">
              Soal {index + 1} dari {total}
            </p>
            <SaveIndicator status={queueStatus} onRetry={() => queueRef.current?.flush()} />
          </div>

          {question ? (
            <article
              aria-labelledby="question-heading"
              className="flex flex-col gap-4 rounded-lg border border-border bg-surface p-4 lg:p-6"
            >
              <h2 id="question-heading" className="sr-only">
                Soal {question.number}
              </h2>
              <p className="whitespace-pre-wrap text-lg font-medium text-text">{question.body}</p>
              {question.image_url ? (
                <button
                  type="button"
                  className="w-full overflow-hidden rounded-md border border-border bg-surface-muted lg:max-w-xl"
                  onClick={() =>
                    setEnlarged({
                      src: question.image_url ?? "",
                      alt: `Gambar soal ${question.number}`,
                    })
                  }
                  aria-label={`Perbesar gambar soal ${question.number}`}
                >
                  <img
                    src={question.image_url}
                    alt={`Gambar soal ${question.number}`}
                    className="max-h-96 w-full object-contain"
                  />
                </button>
              ) : null}
              <div
                role="radiogroup"
                aria-label={`Pilihan jawaban soal ${question.number}`}
                className="flex flex-col gap-3"
              >
                {question.options.map((o, i) => (
                  <ExamOptionCard
                    key={o.id}
                    letter={LETTERS[i] ?? String(i + 1)}
                    body={o.body}
                    imageUrl={o.image_url}
                    state={optionState(question, o.id)}
                    disabled={locked}
                    onSelect={() => choose(question, o.id)}
                  />
                ))}
              </div>
            </article>
          ) : (
            <p role="status" className="rounded-lg border border-border bg-surface p-4 text-text">
              Room ini belum punya soal.
            </p>
          )}

          {/* Desktop: Sebelumnya/Berikutnya di bawah kartu soal. */}
          <nav aria-label="Pindah soal" className="hidden justify-between gap-2 lg:flex">
            <Button
              type="button"
              variant="secondary"
              size="lg"
              aria-label="Soal sebelumnya"
              disabled={index === 0}
              className={iconButton}
              onClick={prev}
            >
              <ChevronLeft aria-hidden="true" />
            </Button>
            <Button
              type="button"
              size="lg"
              aria-label="Soal berikutnya"
              disabled={isLast}
              className={iconButton}
              onClick={next}
            >
              <ChevronRight aria-hidden="true" />
            </Button>
          </nav>
        </main>

        {/* Desktop: navigasi soal tetap di kanan (docs/DESIGN_SYSTEM.md 6). */}
        <aside className="sticky top-24 hidden w-80 shrink-0 flex-col gap-4 rounded-lg border border-border bg-surface p-4 lg:flex">
          <h2 className="text-base font-semibold text-text">Navigasi soal</h2>
          <QuestionNavigator
            total={total}
            current={index}
            answered={answeredSet}
            onSelect={setIndex}
            className="-mt-3"
          />
          {submitButton("w-full")}
        </aside>
      </div>

      {/* HP: bar bawah sticky; di soal terakhir Berikutnya diganti Kirim Jawaban. */}
      <nav
        aria-label="Pindah soal"
        className="sticky bottom-0 z-10 flex gap-2 border-t border-border bg-surface px-4 py-3 lg:hidden"
      >
        <Button
          type="button"
          variant="secondary"
          size="lg"
          aria-label="Soal sebelumnya"
          disabled={index === 0}
          className={iconButton}
          onClick={prev}
        >
          <ChevronLeft aria-hidden="true" />
        </Button>
        <Button
          type="button"
          variant="secondary"
          size="lg"
          aria-label={`Buka navigasi soal, soal ${index + 1} dari ${total}`}
          className={isLast ? "shrink-0 px-3" : "min-w-0 flex-1 px-3"}
          onClick={() => setNavigatorOpen(true)}
        >
          <LayoutGrid aria-hidden="true" />
          {isLast ? `${index + 1}/${total}` : `Soal ${index + 1} dari ${total}`}
        </Button>
        {isLast ? (
          submitButton("min-w-0 flex-1 px-2")
        ) : (
          <Button
            type="button"
            size="lg"
            aria-label="Soal berikutnya"
            className={iconButton}
            onClick={next}
          >
            <ChevronRight aria-hidden="true" />
          </Button>
        )}
      </nav>

      {/* Bottom sheet navigasi soal (HP). */}
      <Dialog open={navigatorOpen} onOpenChange={setNavigatorOpen}>
        <DialogContent placement="bottom" hideClose className="pb-6 pt-4">
          <div className="flex items-start justify-between gap-3">
            <DialogTitle className="text-xl font-bold">Navigasi soal</DialogTitle>
            <Button
              type="button"
              variant="ghost"
              className="px-3 text-primary-700"
              onClick={() => setNavigatorOpen(false)}
            >
              Tutup
            </Button>
          </div>
          <QuestionNavigator
            total={total}
            current={index}
            answered={answeredSet}
            onSelect={(i) => {
              setIndex(i);
              setNavigatorOpen(false);
            }}
            className="-mt-4"
          />
          {submitButton("w-full")}
        </DialogContent>
      </Dialog>

      <Dialog
        open={enlarged !== null}
        onOpenChange={(open) => (open ? undefined : setEnlarged(null))}
      >
        <DialogContent size="lg">
          <DialogHeader>
            <DialogTitle>{enlarged?.alt}</DialogTitle>
          </DialogHeader>
          {enlarged ? (
            <img
              src={enlarged.src}
              alt={enlarged.alt}
              className="max-h-[80dvh] w-full object-contain"
            />
          ) : null}
        </DialogContent>
      </Dialog>

      <Suspense fallback={null}>
        <FocusWarning
          open={warningOpen && violationCount >= 1 && violationCount < focusLimit}
          count={violationCount}
          limit={focusLimit}
          reporting={(violationQueueRef.current?.size ?? 0) > 0 && !online}
          onClose={() => setWarningOpen(false)}
        />
      </Suspense>

      <LiteConfirmDialog
        open={confirmOpen}
        onOpenChange={setConfirmOpen}
        title="Kirim jawaban?"
        description={
          unanswered > 0
            ? `Masih ada ${unanswered} soal belum dijawab. Kirim sekarang?`
            : "Semua soal sudah dijawab. Kirim sekarang?"
        }
        confirmLabel="Kirim Jawaban"
        processing={submit.isPending}
        onConfirm={doSubmit}
      >
        <p className="text-sm text-text-muted">Setelah dikirim, jawaban tidak bisa diubah lagi.</p>
      </LiteConfirmDialog>
    </div>
  );
}
