import { useQuery } from "@tanstack/react-query";
import { useBlocker } from "@tanstack/react-router";
import { CheckCheck } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { ApiError, errorMessage, type AiDraft, type RoomItem } from "@/api/client";
import { PageHead } from "@/components/teacher/PageHead";
import { Banner } from "@/components/ui/banner";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { fieldErrors } from "@/lib/admin/errors";
import {
  AI_LEAVE_TITLE,
  AI_MORE_HINT,
  AI_REVIEW_REMINDER,
  AI_REVIEW_TITLE,
  AI_ROOM_ACTIVATED,
  AI_SAVE_LOCKED,
  acceptAll,
  aiStatusQueryOptions,
  draftExpiryText,
  generationQueryOptions,
  isSaved,
  questionsQueryOptions,
  reviewCounts,
  reviewSummary,
  toReviewItems,
  useSaveDrafts,
  withoutImage,
  type DraftDecision,
  type ReviewItem,
} from "@/lib/teacher";

import { ReviewDraftCard } from "./ReviewDraftCard";
import { ReviewSaveBar } from "./ReviewSaveBar";

export const DRAFTS_GONE_MESSAGE = "Draf ini sudah disimpan atau tidak berlaku lagi.";

/** Ask for new signed picture URLs this long before the old ones expire. */
const URL_REFRESH_MARGIN_MS = 60_000;
const URL_REFRESH_MIN_MS = 5_000;

export interface AiReviewScreenProps {
  room: RoomItem;
  generationId: string;
  /** Kembali ke editor tanpa menyimpan. */
  onExit: () => void;
  /** Soal tersimpan: id soal baru pertama dan jumlahnya. */
  onSaved: (firstQuestionId: string | undefined, count: number) => void;
}

/**
 * Layar "Tinjau draf soal" (frame 6A–6C, 7G, 7H, 9C): draf dari AI belum
 * masuk room; guru menerima, mengubah, atau membuang tiap draf, lalu Simpan
 * ke room dalam satu transaksi. Teks AI selalu dirender sebagai teks biasa.
 * Gambar draf (S20) memakai URL bertanda tangan yang berumur 15 menit, jadi
 * layar ini memintanya lagi sebelum habis.
 */
export function AiReviewScreen({ room, generationId, onExit, onSaved }: AiReviewScreenProps) {
  const generation = useQuery(generationQueryOptions(room.id, generationId));
  const status = useQuery(aiStatusQueryOptions(room.id));
  const questions = useQuery(questionsQueryOptions(room.id));
  const save = useSaveDrafts(room.id);

  const [items, setItems] = useState<ReviewItem[] | null>(null);
  const [editingKey, setEditingKey] = useState<number | null>(null);
  const [roomLocked, setRoomLocked] = useState(false);
  const [saveError, setSaveError] = useState<string | undefined>();
  const leaving = useRef(false);

  const data = generation.data;
  const drafts = data?.status === "succeeded" && data.saved_count === 0 ? data.drafts : [];
  // Keputusan guru hidup di layar ini; draf dari server hanya titik awalnya.
  if (items === null && drafts.length > 0) setItems(toReviewItems(drafts));

  // Signed picture URLs are short-lived: ask for new ones shortly before
  // they expire. The teacher's decisions live in `items` and are not touched.
  const urlsExpireAt = data?.image_urls_expire_at;
  const refetchGeneration = generation.refetch;
  useEffect(() => {
    if (!urlsExpireAt) return;
    const wait = new Date(urlsExpireAt).getTime() - Date.now() - URL_REFRESH_MARGIN_MS;
    const timer = setTimeout(() => void refetchGeneration(), Math.max(wait, URL_REFRESH_MIN_MS));
    return () => clearTimeout(timer);
  }, [urlsExpireAt, refetchGeneration]);
  const freshUrls = new Map(
    drafts.flatMap((draft) => (draft.image_key ? [[draft.image_key, draft] as const] : [])),
  );
  const withFreshUrls = (draft: AiDraft): AiDraft => {
    const fresh = draft.image_key ? freshUrls.get(draft.image_key) : undefined;
    return fresh
      ? { ...draft, image_url: fresh.image_url, image_thumb_url: fresh.image_thumb_url }
      : draft;
  };

  const list = items ?? [];
  const counts = reviewCounts(list);
  const dirty = editingKey !== null || list.some((item) => item.decision !== "undecided");
  const blocker = useBlocker({
    shouldBlockFn: () => dirty && !leaving.current,
    enableBeforeUnload: () => dirty && !leaving.current,
    withResolver: true,
  });

  const crumbs = [
    { label: "Daftar Room", to: "/guru/room" },
    { label: room.title, to: "/guru/room/$id/soal", params: { id: room.id } },
    { label: AI_REVIEW_TITLE },
  ];

  if (generation.isPending) {
    return (
      <p className="text-sm text-text-muted" aria-live="polite">
        Memuat draf…
      </p>
    );
  }
  if (generation.isError || list.length === 0) {
    return (
      <>
        <PageHead title={AI_REVIEW_TITLE} crumbs={crumbs} />
        <Banner
          variant="info"
          action={
            <Button type="button" variant="secondary" size="sm" onClick={onExit}>
              Kembali ke editor soal
            </Button>
          }
        >
          {generation.isError ? errorMessage(generation.error) : DRAFTS_GONE_MESSAGE}
        </Banner>
      </>
    );
  }

  const setDecision = (key: number, decision: DraftDecision, draft?: AiDraft) =>
    setItems((current) =>
      (current ?? []).map((item) =>
        item.key === key ? { ...item, decision, draft: draft ?? item.draft } : item,
      ),
    );

  const capacity = status.data?.room_capacity_left;
  const over = capacity !== undefined && counts.accepted > capacity;
  const disabledReason = roomLocked
    ? AI_SAVE_LOCKED
    : over
      ? `Room ini hanya bisa menampung ${capacity} soal lagi. Buang ${counts.accepted - capacity} soal yang diterima agar bisa disimpan.`
      : editingKey !== null
        ? "Selesaikan dulu soal yang sedang diubah."
        : undefined;
  const startNumber = (questions.data?.items.length ?? room.question_count) + 1;

  const submit = () => {
    setSaveError(undefined);
    const accepted = list.filter((item) => isSaved(item.decision));
    save.mutate(
      {
        generation_id: generationId,
        questions: accepted.map((item) => ({
          body: item.draft.body,
          image_key: item.draft.image_key ?? undefined,
          options: item.draft.options.map((option) => ({
            body: option.body,
            is_correct: option.is_correct,
          })),
        })),
      },
      {
        onSuccess: (saved) => {
          leaving.current = true;
          onSaved(saved.questions[0]?.id, saved.questions.length);
        },
        onError: (error) => {
          void status.refetch();
          if (error instanceof ApiError && error.code === "ROOM_LOCKED") {
            setRoomLocked(true);
          } else if (error instanceof ApiError && error.code === "VALIDATION_ERROR") {
            const fields = fieldErrors(error);
            setSaveError(fields.questions ?? fields.generation_id ?? error.message);
          } else {
            setSaveError(errorMessage(error));
          }
        },
      },
    );
  };

  const expires = draftExpiryText(data?.drafts_expire_at);
  const produced = data?.produced_count ?? list.length;
  const requested = data?.requested_count ?? list.length;
  const discardedByServer = data?.discarded_count ?? 0;

  return (
    <>
      <PageHead
        title={AI_REVIEW_TITLE}
        crumbs={crumbs}
        description={AI_REVIEW_REMINDER}
        actions={
          <>
            <Button type="button" variant="ghost" onClick={onExit}>
              Kembali ke editor
            </Button>
            <Button
              type="button"
              variant="secondary"
              disabled={counts.undecided === 0 || save.isPending}
              onClick={() => setItems((current) => acceptAll(current ?? []))}
            >
              <CheckCheck aria-hidden="true" />
              Terima semua
            </Button>
          </>
        }
      />

      {roomLocked ? (
        <Banner
          variant="danger"
          action={
            <Button
              type="button"
              variant="secondary"
              size="sm"
              onClick={() => {
                leaving.current = true;
                onExit();
              }}
            >
              Kembali ke room
            </Button>
          }
        >
          {AI_ROOM_ACTIVATED}
        </Banner>
      ) : null}
      {saveError ? (
        <Banner variant="warning" title="Soal belum tersimpan">
          {saveError}
        </Banner>
      ) : null}
      {produced < requested || discardedByServer > 0 ? (
        <Banner variant="info" title={`${produced} dari ${requested} soal berhasil dibuat`}>
          {discardedByServer > 0
            ? `${discardedByServer} soal dibuang karena formatnya tidak lengkap. `
            : ""}
          {AI_MORE_HINT}
        </Banner>
      ) : null}

      <p className="text-sm font-medium text-text" aria-live="polite">
        {reviewSummary(list)}
        {expires ? (
          <span className="font-normal text-text-muted"> · draf tersimpan sampai {expires}</span>
        ) : null}
      </p>

      <div className="flex flex-col gap-3">
        {list.map((item, index) => (
          <ReviewDraftCard
            key={item.key}
            number={index + 1}
            draft={withFreshUrls(item.draft)}
            decision={item.decision}
            editing={editingKey === item.key}
            disabled={save.isPending || (editingKey !== null && editingKey !== item.key)}
            onToggleAccept={() =>
              setDecision(item.key, isSaved(item.decision) ? "undecided" : "accepted")
            }
            onEdit={() => setEditingKey(item.key)}
            onCancelEdit={() => setEditingKey(null)}
            onApply={(draft) => {
              setDecision(item.key, "modified", draft);
              setEditingKey(null);
            }}
            onDiscard={() => setDecision(item.key, "discarded")}
            onRestore={() => setDecision(item.key, "undecided")}
            onRemoveImage={() => setDecision(item.key, item.decision, withoutImage(item.draft))}
          />
        ))}
      </div>

      <ReviewSaveBar
        acceptedCount={counts.accepted}
        startNumber={startNumber}
        disabledReason={disabledReason}
        saving={save.isPending}
        onSave={submit}
      />

      <ConfirmDialog
        open={blocker.status === "blocked"}
        onOpenChange={(open) => !open && blocker.reset?.()}
        title={AI_LEAVE_TITLE}
        description={
          expires
            ? `Pilihan dan perubahan di layar ini akan hilang. Draf masih bisa ditinjau lagi sampai ${expires}.`
            : "Pilihan dan perubahan di layar ini akan hilang."
        }
        confirmLabel="Tinggalkan"
        cancelLabel="Tetap di sini"
        destructive
        onConfirm={() => blocker.proceed?.()}
      />
    </>
  );
}
