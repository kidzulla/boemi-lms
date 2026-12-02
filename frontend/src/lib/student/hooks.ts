import { useMutation } from "@tanstack/react-query";

import {
  api,
  type ExamSaveAnswerResponse,
  type ExamViolationResponse,
  type ViolationKind,
} from "@/api/client";
import { unwrap } from "@/lib/admin/queries";

/** Mulai atau lanjutkan attempt (idempoten; `session_id` baru tiap panggilan). */
export function useStartAttempt() {
  return useMutation({
    mutationFn: async (code: string) =>
      unwrap(await api.POST("/student/rooms/{code}/attempt", { params: { path: { code } } })),
  });
}

export interface SaveAnswerInput {
  attemptId: string;
  sessionId: string;
  questionId: string;
  optionId: string;
  clientSeq: number;
}

/** Satu autosave; dipakai `AnswerQueue` lewat `send`. */
export async function saveAnswerRequest(input: SaveAnswerInput): Promise<ExamSaveAnswerResponse> {
  return unwrap(
    await api.PUT("/student/attempts/{id}/answers/{qid}", {
      params: {
        path: { id: input.attemptId, qid: input.questionId },
        header: { "X-Attempt-Session": input.sessionId },
      },
      body: { option_id: input.optionId, client_seq: input.clientSeq },
    }),
  );
}

export function useSaveAnswer() {
  return useMutation({ mutationFn: saveAnswerRequest });
}

export function useSubmitAttempt() {
  return useMutation({
    mutationFn: async ({ attemptId, sessionId }: { attemptId: string; sessionId: string }) =>
      unwrap(
        await api.POST("/student/attempts/{id}/submit", {
          params: { path: { id: attemptId }, header: { "X-Attempt-Session": sessionId } },
        }),
      ),
  });
}

export interface ReportViolationInput {
  attemptId: string;
  sessionId: string;
  kind: ViolationKind;
  occurredAt: string;
  durationMs?: number;
}

/** Laporkan satu pelanggaran fokus (docs/TRD.md 6.4); dipakai `ViolationQueue`. */
export async function reportViolationRequest(
  input: ReportViolationInput,
): Promise<ExamViolationResponse> {
  return unwrap(
    await api.POST("/student/attempts/{id}/violations", {
      params: {
        path: { id: input.attemptId },
        header: { "X-Attempt-Session": input.sessionId },
      },
      body: { kind: input.kind, occurred_at: input.occurredAt, duration_ms: input.durationMs },
    }),
  );
}

export function useReportViolation() {
  return useMutation({ mutationFn: reportViolationRequest });
}

/**
 * Beacon `page_closed` saat `pagehide` (docs/TRD.md 6.4): `fetch` dengan
 * `keepalive` supaya request selesai walau halaman ditutup, dan bisa membawa
 * header CSRF + sesi attempt yang tidak bisa dikirim `navigator.sendBeacon`.
 * Dicatat server dan dihitung sebagai pelanggaran saat siswa melanjutkan.
 */
export function sendPageClosedBeacon(attemptId: string, sessionId: string): void {
  try {
    void fetch(`/api/v1/student/attempts/${encodeURIComponent(attemptId)}/violations`, {
      method: "POST",
      keepalive: true,
      credentials: "same-origin",
      headers: {
        "Content-Type": "application/json",
        "X-Requested-With": "XMLHttpRequest",
        "X-Attempt-Session": sessionId,
      },
      body: JSON.stringify({ kind: "page_closed", occurred_at: new Date().toISOString() }),
    }).catch(() => undefined);
  } catch {
    // Halaman sedang ditutup; tidak ada yang bisa dilakukan lagi.
  }
}
