import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef, useState, type ReactNode } from "react";

import { ApiError, errorMessage, type AiGenerationResponse, type RoomItem } from "@/api/client";
import { Banner } from "@/components/ui/banner";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { LOCKED_MESSAGE } from "@/components/ui/question-editor";
import { useToast } from "@/components/ui/toast";
import { fieldErrors } from "@/lib/admin/errors";
import {
  AI_CANCELLED_TOAST,
  AI_DAILY_LIMIT,
  AI_MONTHLY_LIMIT,
  AI_UNAVAILABLE,
  TOPIC_MAX,
  aiButtonHint,
  aiButtonState,
  aiStatusQueryOptions,
  draftExpiryText,
  failureMessage,
  failureRetryable,
  formValuesForRoom,
  formValuesFromParams,
  generationQueryOptions,
  monthlyResetText,
  quotaResetText,
  requestSummary,
  toGenerateParams,
  useGenerationAction,
  useStartGeneration,
  type AiFormValues,
  type RoomFormValues,
} from "@/lib/teacher";

import { AiGenerateButton } from "./AiGenerateButton";
import { AiGenerateForm, type AiFormNotice } from "./AiGenerateForm";
import { AiDraftsReadyCard, AiGenerationStatusCard } from "./AiGenerationStatusCard";
import { RelevanceDialog } from "./RelevanceDialog";

export const CONFIRMATION_EXPIRED_MESSAGE =
  "Peringatan topik tidak dijawab dalam 10 menit, jadi permintaan dibatalkan. Jatah hari ini tidak berkurang.";
export const DISCARD_TITLE = "Buang draf soal?";

export interface AiAssistOptions {
  room: RoomItem;
  /** Room Draf yang soalnya masih bisa diubah (FR-88). */
  editable: boolean;
  /** Batas soal room dari server (`max_questions`), bukan angka tetap. */
  maxQuestions: number;
  /** Simpan soal yang sedang diubah sebelum form dibuka; `false` membatalkan. */
  beforeOpen: () => Promise<boolean>;
  onReview: (generationId: string) => void;
}

export interface AiAssist {
  /** Editor harus dikunci: permintaan masih berjalan (frame 3). */
  waiting: boolean;
  /** Tombol untuk `PageHead`, di kiri Aktifkan room. */
  button: ReactNode;
  /** Kartu status, kartu draf siap, atau banner gagal, di atas editor. */
  panel: ReactNode;
  /** Form, dialog Sebagian relevan, dan konfirmasi buang draf. */
  dialogs: ReactNode;
}

function isRunning(generation: AiGenerationResponse | undefined): boolean {
  return (
    generation?.status === "relevance_check" ||
    generation?.status === "awaiting_confirmation" ||
    generation?.status === "generating"
  );
}

/**
 * Alur "Buat soal dengan AI" di editor soal (spek desain M2 bagian 3):
 * form → menunggu (editor terkunci) → Sebagian relevan / Tidak relevan →
 * draf siap ditinjau. Status selalu dari server: permintaan yang dimulai di
 * tab lain atau sebelum muat ulang dilanjutkan di sini, dan draf yang belum
 * disimpan ditawarkan lagi (K8).
 */
export function useAiAssist({
  room,
  editable,
  maxQuestions,
  beforeOpen,
  onReview,
}: AiAssistOptions): AiAssist {
  const roomId = room.id;
  const { toast } = useToast();
  const status = useQuery({ ...aiStatusQueryOptions(roomId), enabled: editable });
  const start = useStartGeneration(roomId);
  const confirm = useGenerationAction(roomId, "confirm");
  const cancel = useGenerationAction(roomId, "cancel");
  const discard = useGenerationAction(roomId, "discard");

  /** Permintaan yang diikuti halaman ini sampai selesai. */
  const [tracked, setTracked] = useState<{ id: string; resumed: boolean } | null>(null);
  const [formOpen, setFormOpen] = useState(false);
  const [formRound, setFormRound] = useState(0);
  /** Isian terakhir, terikat ke room-nya supaya tidak terbawa ke room lain. */
  const [last, setLast] = useState<RoomFormValues | null>(null);
  const [notice, setNotice] = useState<AiFormNotice | undefined>();
  const [serverErrors, setServerErrors] = useState<Record<string, string>>({});
  const [failure, setFailure] = useState<string | null>(null);
  const [failureRetry, setFailureRetry] = useState(true);
  const [confirmDiscard, setConfirmDiscard] = useState(false);
  const buttonRef = useRef<HTMLButtonElement>(null);
  /** Hasil akhir yang sudah ditangani (toast, banner, form), supaya tidak diulang. */
  const handled = useRef<string | null>(null);
  const setLastValues = (values: AiFormValues) => setLast({ roomId, values });

  // Halaman editor tetap terpasang saat guru pindah room (hanya `$id` yang
  // berubah), jadi keadaan alur AI room sebelumnya dibuang di sini.
  const [stateRoomId, setStateRoomId] = useState(roomId);
  if (stateRoomId !== roomId) {
    setStateRoomId(roomId);
    setTracked(null);
    setFormOpen(false);
    setNotice(undefined);
    setServerErrors({});
    setFailure(null);
    setFailureRetry(true);
    setConfirmDiscard(false);
  }

  // Permintaan yang masih berjalan dari tab lain atau sebelum muat ulang (7F).
  const activeId = status.data?.active_generation_id ?? null;
  if (editable && !tracked && activeId && handled.current !== activeId) {
    setTracked({ id: activeId, resumed: true });
  }

  const generationId = tracked?.id ?? status.data?.reviewable_generation_id ?? null;
  const query = useQuery({
    ...generationQueryOptions(roomId, generationId ?? ""),
    enabled: editable && generationId !== null,
  });
  const generation = generationId && query.data?.id === generationId ? query.data : undefined;
  const waiting = isRunning(generation);
  const reviewable =
    generation?.status === "succeeded" &&
    generation.drafts.length > 0 &&
    generation.saved_count === 0;

  const openForm = (values: AiFormValues | null, next?: AiFormNotice) => {
    if (values) setLastValues(values);
    setNotice(next);
    setServerErrors({});
    setFormRound((round) => round + 1);
    setFormOpen(true);
  };

  // Hasil akhir dari tugas latar tidak pernah menjadi kode HTTP: dibaca dari polling.
  useEffect(() => {
    if (!generation || !tracked || tracked.id !== generation.id) return;
    if (isRunning(generation) || handled.current === generation.id) return;
    if (generation.status === "succeeded" && generation.drafts.length > 0) return;
    handled.current = generation.id;
    void status.refetch();
    const values = formValuesFromParams(generation.params);
    setTracked(null);
    if (generation.status === "blocked") {
      const relevance = generation.relevance;
      openForm(values, {
        variant: "danger",
        text: `Topik ini tidak sesuai dengan ${generation.params.subject} kelas ${generation.params.grade}. ${relevance?.reason ?? ""}`.trim(),
        suggestions: relevance?.suggestions ?? [],
      });
    } else if (generation.status === "failed") {
      setLastValues(values);
      setFailure(failureMessage(generation.error_code));
      setFailureRetry(failureRetryable(generation.error_code));
    } else if (generation.status === "cancelled") {
      setLastValues(values);
      if (generation.error_code === "confirmation_expired") {
        setFailure(CONFIRMATION_EXPIRED_MESSAGE);
        setFailureRetry(true);
      }
    }
    // `openForm` dan `status` stabil untuk keperluan ini; pemicunya status permintaan.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [generation?.id, generation?.status, tracked?.id]);

  const open = async () => {
    if (!status.data || !(await beforeOpen())) return;
    setFailure(null);
    openForm(formValuesForRoom(roomId, status.data, last));
  };

  const submit = (values: AiFormValues) => {
    setLastValues(values);
    setServerErrors({});
    setNotice(undefined);
    start.mutate(toGenerateParams(values), {
      onSuccess: (created) => {
        handled.current = null;
        setTracked({ id: created.id, resumed: false });
        setFormOpen(false);
        setFailure(null);
      },
      onError: (error) => {
        void status.refetch();
        if (!(error instanceof ApiError)) {
          setNotice({ variant: "warning", text: errorMessage(error) });
          return;
        }
        switch (error.code) {
          case "VALIDATION_ERROR": {
            const fields = fieldErrors(error);
            setServerErrors(fields);
            // Sekolah mematikan gambar soal setelah form dibuka: pilihannya
            // hilang dari form, jadi alasannya tampil di atas form.
            if (fields.include_figures) {
              setNotice({ variant: "warning", text: fields.include_figures });
            }
            break;
          }
          case "AI_GENERATE_IN_PROGRESS":
            if (error.generationId) setTracked({ id: error.generationId, resumed: true });
            setFormOpen(false);
            break;
          case "AI_DAILY_LIMIT_REACHED":
            setNotice({
              variant: "warning",
              text: [AI_DAILY_LIMIT, quotaResetText(error.resetsAt)].filter(Boolean).join(" "),
            });
            break;
          case "AI_MONTHLY_LIMIT_REACHED":
            setNotice({
              variant: "warning",
              text: [AI_MONTHLY_LIMIT, monthlyResetText(error.resetsAt)].filter(Boolean).join(" "),
            });
            break;
          case "AI_DISABLED":
            setNotice({ variant: "warning", text: AI_UNAVAILABLE });
            break;
          case "ROOM_LOCKED":
            setNotice({ variant: "warning", text: LOCKED_MESSAGE });
            break;
          default:
            setNotice({ variant: "warning", text: error.message });
        }
      },
    });
  };

  const onError = (error: unknown) => toast({ title: errorMessage(error), variant: "error" });

  /** `suggestedTopic`: saran yang dipilih di dialog Sebagian relevan, pengganti topik lama. */
  const cancelRequest = (reopenForm: boolean, suggestedTopic?: string) => {
    if (!generation) return;
    const previous = formValuesFromParams(generation.params);
    const values =
      suggestedTopic === undefined
        ? previous
        : { ...previous, topic: suggestedTopic.slice(0, TOPIC_MAX) };
    cancel.mutate(generation.id, {
      onSuccess: (result) => {
        handled.current = result.id;
        setTracked(null);
        setLastValues(values);
        if (reopenForm) openForm(values);
        else toast({ title: AI_CANCELLED_TOAST, variant: "info" });
      },
      onError,
    });
  };

  const state = aiButtonState({ editable, status: status.data, waiting, reviewable });
  const button = (
    <AiGenerateButton
      state={state}
      hint={aiButtonHint(state, status.data, maxQuestions)}
      onClick={() => void open()}
      buttonRef={buttonRef}
    />
  );

  const hasTargets = room.target_classes.length > 0;
  const panel = !editable ? null : (
    <>
      {failure ? (
        <Banner
          variant="danger"
          action={
            failureRetry ? (
              <Button type="button" variant="secondary" size="sm" onClick={() => void open()}>
                Coba lagi
              </Button>
            ) : undefined
          }
        >
          {failure}
        </Banner>
      ) : null}
      {generation && waiting ? (
        <AiGenerationStatusCard
          phase={generation.status === "generating" ? "generating" : "relevance_check"}
          summary={requestSummary(generation.params)}
          topic={generation.params.topic}
          resumed={tracked?.resumed ?? false}
          cancelling={cancel.isPending}
          onCancel={() => cancelRequest(false)}
        />
      ) : null}
      {generation && reviewable ? (
        <AiDraftsReadyCard
          count={generation.drafts.length}
          summary={requestSummary(generation.params)}
          expiresText={draftExpiryText(generation.drafts_expire_at)}
          discarding={discard.isPending}
          onReview={() => onReview(generation.id)}
          onDiscard={() => setConfirmDiscard(true)}
        />
      ) : null}
    </>
  );

  const dialogs = !editable ? null : (
    <>
      {status.data ? (
        <AiGenerateForm
          key={formRound}
          open={formOpen}
          onOpenChange={(next) => {
            setFormOpen(next);
            if (!next) requestAnimationFrame(() => buttonRef.current?.focus());
          }}
          initial={formValuesForRoom(roomId, status.data, last)}
          subjects={status.data.subjects}
          remaining={status.data.remaining_today}
          dailyLimit={status.data.daily_limit}
          capacity={status.data.room_capacity_left}
          questionLimit={status.data.max_questions_per_request}
          figuresAvailable={status.data.figures_available}
          gradeHint={
            status.data.suggested_grade
              ? "Terisi dari kelas sasaran room"
              : hasTargets
                ? "Kelas sasaran room berbeda tingkat. Pilih salah satu."
                : undefined
          }
          subjectHint={
            status.data.suggested_subject
              ? "Terisi dari mata pelajaran room"
              : "Mapel room tidak ada di daftar kurikulum. Pilih yang paling sesuai."
          }
          notice={notice}
          serverErrors={serverErrors}
          submitting={start.isPending}
          onSubmit={submit}
        />
      ) : null}
      {generation ? (
        <RelevanceDialog
          open={generation.status === "awaiting_confirmation"}
          subject={generation.params.subject}
          grade={generation.params.grade}
          reason={generation.relevance?.reason ?? ""}
          topic={generation.params.topic}
          suggestions={generation.relevance?.suggestions ?? []}
          processing={confirm.isPending ? "continue" : cancel.isPending ? "edit" : null}
          onContinue={() => confirm.mutate(generation.id, { onError })}
          onEditTopic={() => cancelRequest(true)}
          onPickSuggestion={(suggestion) => cancelRequest(true, suggestion)}
        />
      ) : null}
      <ConfirmDialog
        open={confirmDiscard}
        onOpenChange={(next) => !next && setConfirmDiscard(false)}
        title={DISCARD_TITLE}
        description={`${generation?.drafts.length ?? 0} draf ini dihapus dan tidak bisa dikembalikan.`}
        confirmLabel="Buang draf"
        destructive
        processing={discard.isPending}
        onConfirm={() => {
          if (!generation) return;
          discard.mutate(generation.id, {
            onSuccess: (result) => {
              handled.current = result.id;
              setTracked(null);
              setConfirmDiscard(false);
              toast({ title: "Draf soal dibuang.", variant: "info" });
            },
            onError: (error) => {
              setConfirmDiscard(false);
              onError(error);
            },
          });
        }}
      />
    </>
  );

  return { waiting, button, panel, dialogs };
}
