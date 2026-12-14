import { useQuery } from "@tanstack/react-query";
import { Link, createFileRoute, useNavigate } from "@tanstack/react-router";
import { Check, Copy, Eye, Loader2, Settings2 } from "lucide-react";
import { useRef, useState } from "react";

import {
  ApiError,
  errorMessage,
  type QuestionInputBody,
  type RoomItem,
  type RoomProblem,
} from "@/api/client";
import { ActivateRoomControl } from "@/components/teacher/ActivateRoomControl";
import { ActivationProblems } from "@/components/teacher/ActivationProblems";
import { ExportQuestionsControl } from "@/components/teacher/ExportQuestionsControl";
import { useAiAssist } from "@/components/teacher/ai/AiAssist";
import { AiReviewScreen } from "@/components/teacher/ai/AiReviewScreen";
import { PageHead } from "@/components/teacher/PageHead";
import { RoomForm } from "@/components/teacher/RoomForm";
import { Banner } from "@/components/ui/banner";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  LOCKED_MESSAGE,
  QuestionEditor,
  type QuestionEditorHandle,
} from "@/components/ui/question-editor";
import { NEW_QUESTION, QuestionList, QuestionNumberGrid } from "@/components/ui/question-list";
import { StatusBadge } from "@/components/ui/status-badge";
import { useToast } from "@/components/ui/toast";
import { fieldErrors } from "@/lib/admin/errors";
import { usePageTitle } from "@/lib/branding/BrandingProvider";
import {
  assignmentsQueryOptions,
  classNames,
  formatTime,
  ONCE_ACTIVE_MESSAGE,
  questionReadiness,
  questionsQueryOptions,
  roomQueryOptions,
  useCreateQuestion,
  useDeleteQuestion,
  useDuplicateRoom,
  useReorderQuestions,
  useUpdateQuestion,
  useUpdateRoom,
  useUploadImage,
} from "@/lib/teacher";
import { cn } from "@/lib/utils";

export const Route = createFileRoute("/_authed/guru/room/$id/soal")({
  // `?soal=<id>`: soal yang disorot (dari daftar masalah aktivasi, S4).
  // `?tinjau=<id permintaan>`: layar "Tinjau draf soal" dari AI (S19); Back dan
  // muat ulang tetap berada di layar itu.
  validateSearch: (search: Record<string, unknown>): { soal?: string; tinjau?: string } => ({
    soal: typeof search.soal === "string" && search.soal ? search.soal : undefined,
    tinjau: typeof search.tinjau === "string" && search.tinjau ? search.tinjau : undefined,
  }),
  component: QuestionsPage,
});

function moved(ids: string[], from: number, to: number): string[] {
  const next = [...ids];
  const [item] = next.splice(from, 1);
  if (item !== undefined) next.splice(to, 0, item);
  return next;
}

function QuestionsPage() {
  const { id } = Route.useParams();
  const { tinjau } = Route.useSearch();
  const room = useQuery(roomQueryOptions(id));
  usePageTitle(room.data ? `Tulis Soal · ${room.data.title}` : "Tulis Soal");

  if (room.isPending) {
    return (
      <p className="text-sm text-text-muted" aria-live="polite">
        Memuat room…
      </p>
    );
  }
  if (room.isError || !room.data) {
    return (
      <Banner
        variant="warning"
        action={
          <Button asChild variant="secondary" size="sm">
            <Link to="/guru/room">Kembali ke daftar</Link>
          </Button>
        }
      >
        {errorMessage(room.error)}
      </Banner>
    );
  }
  if (tinjau && room.data.status === "draft" && room.data.questions_editable) {
    return <ReviewPage room={room.data} generationId={tinjau} />;
  }
  return <QuestionsEditor room={room.data} />;
}

function ReviewPage({ room, generationId }: { room: RoomItem; generationId: string }) {
  const navigate = useNavigate();
  const { toast } = useToast();
  const back = (soal?: string) =>
    void navigate({ to: "/guru/room/$id/soal", params: { id: room.id }, search: { soal } });
  return (
    <AiReviewScreen
      room={room}
      generationId={generationId}
      onExit={() => back()}
      onSaved={(firstQuestionId, count) => {
        toast({ title: `${count} soal ditambahkan ke room.`, variant: "success" });
        back(firstQuestionId);
      }}
    />
  );
}

function QuestionsEditor({ room }: { room: RoomItem }) {
  const id = room.id;
  const { soal: highlightId } = Route.useSearch();
  const navigate = useNavigate();
  const { toast } = useToast();
  const questions = useQuery(questionsQueryOptions(id));
  const assignments = useQuery(assignmentsQueryOptions);

  const create = useCreateQuestion(id);
  const update = useUpdateQuestion(id);
  const remove = useDeleteQuestion(id);
  const reorder = useReorderQuestions(id);
  const upload = useUploadImage();
  const duplicate = useDuplicateRoom();
  const updateRoom = useUpdateRoom();

  const editorRef = useRef<QuestionEditorHandle>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [deleting, setDeleting] = useState<{ id: string; number: number } | null>(null);
  const [serverErrors, setServerErrors] = useState<Record<string, string>>({});
  const [formError, setFormError] = useState<string | undefined>();
  const [listError, setListError] = useState<string | undefined>();
  const [problems, setProblems] = useState<RoomProblem[]>([]);
  const [lastSaved, setLastSaved] = useState<number | null>(null);
  const [confirmDuplicate, setConfirmDuplicate] = useState(false);
  const [editing, setEditing] = useState(false);
  const [settingsErrors, setSettingsErrors] = useState<Record<string, string>>({});
  const [settingsError, setSettingsError] = useState<string | undefined>();

  const data = questions.data;
  const items = data?.items ?? [];
  const locked = !room.questions_editable;
  const isDraft = room.status === "draft";
  const maxQuestions = data?.max_questions ?? 100;
  const readiness = questionReadiness(items);

  // Pilihan efektif: pilihan guru → soal yang disorot → soal pertama → soal baru.
  const exists = (qid: string | null) => qid !== null && items.some((q) => q.id === qid);
  const current =
    selected === NEW_QUESTION && !locked
      ? NEW_QUESTION
      : exists(selected)
        ? selected
        : exists(highlightId ?? null)
          ? (highlightId ?? null)
          : (items[0]?.id ?? (locked || !data ? null : NEW_QUESTION));
  const index = items.findIndex((q) => q.id === current);
  const question = index >= 0 ? items[index] : undefined;
  const isNew = current === NEW_QUESTION;
  const ids = items.map((q) => q.id);
  const saving = create.isPending || update.isPending || reorder.isPending || remove.isPending;

  /** Simpan soal yang sedang diubah lalu pindah; batal bila validasi/simpan gagal. */
  const go = async (target: string) => {
    if (target === current) return;
    const editor = editorRef.current;
    if (editor && editor.isDirty() && !(await editor.save())) return;
    setServerErrors({});
    setFormError(undefined);
    setSelected(target);
  };

  // Buat soal dengan AI (S19): tombol, kartu status, dan dialognya. Selama
  // permintaan berjalan editor dikunci; Pratinjau tetap bisa dibuka.
  const ai = useAiAssist({
    room,
    editable: isDraft && !locked,
    maxQuestions,
    beforeOpen: async () => {
      const editor = editorRef.current;
      return !editor || !editor.isDirty() || editor.save();
    },
    onReview: (generationId) =>
      void navigate({
        to: "/guru/room/$id/soal",
        params: { id },
        search: { tinjau: generationId },
      }),
  });
  const waitingProps = ai.waiting ? { inert: true, "aria-busy": true } : {};

  const onMutationError = (err: unknown) => {
    if (err instanceof ApiError && err.code === "VALIDATION_ERROR") {
      const fe = fieldErrors(err);
      setServerErrors(fe);
      if (Object.keys(fe).length === 0) setFormError(err.message);
    } else if (err instanceof ApiError && err.code === "ROOM_LOCKED") {
      setFormError(LOCKED_MESSAGE);
    } else {
      setFormError(errorMessage(err));
    }
  };

  const submitQuestion = async (body: QuestionInputBody) => {
    setServerErrors({});
    setFormError(undefined);
    try {
      if (isNew || !question) {
        const q = await create.mutateAsync(body);
        setSelected(q.id);
        toast({ title: `Soal ${q.position} ditambahkan`, variant: "success" });
      } else {
        const q = await update.mutateAsync({ qid: question.id, body });
        toast({ title: `Soal ${q.position} disimpan`, variant: "success" });
      }
      setLastSaved(Date.now());
      setProblems([]);
    } catch (err) {
      onMutationError(err);
      throw err;
    }
  };

  const move = (dir: -1 | 1) => {
    if (index < 0) return;
    setListError(undefined);
    reorder.mutate(
      { question_ids: moved(ids, index, index + dir) },
      {
        onSuccess: () => setLastSaved(Date.now()),
        onError: (err) => setListError(errorMessage(err)),
      },
    );
  };

  const prevId = isNew ? items[items.length - 1]?.id : index > 0 ? items[index - 1]?.id : undefined;
  const nextId = isNew ? undefined : index >= 0 ? items[index + 1]?.id : undefined;

  const openQuestion = (problem: RoomProblem) => {
    if (problem.question_id) void go(problem.question_id);
    else if (!locked) void go(NEW_QUESTION);
  };

  const meta = [
    `${room.subject.name} · ${room.target_classes.length === 0 ? "tanpa kelas sasaran" : classNames(room.target_classes)}`,
    `${items.length || room.question_count} soal`,
    `${room.duration_minutes} menit`,
    <>
      Room ID <b className="font-mono text-text">{room.code}</b>
    </>,
    saving ? (
      <span aria-live="polite" className="inline-flex items-center gap-1">
        <Loader2 className="size-4 animate-spin" aria-hidden="true" />
        Menyimpan…
      </span>
    ) : (
      <span aria-live="polite" className="inline-flex items-center gap-1 text-success-600">
        <Check className="size-4" aria-hidden="true" />
        Tersimpan {formatTime(lastSaved ?? room.updated_at)}
      </span>
    ),
  ];

  return (
    <>
      <PageHead
        title={room.title}
        crumbs={[{ label: "Daftar Room", to: "/guru/room" }, { label: room.title }]}
        badge={<StatusBadge kind={room.status} />}
        meta={meta}
        actions={
          <>
            {isDraft ? (
              <Button
                type="button"
                variant="ghost"
                disabled={ai.waiting}
                onClick={() => setEditing(true)}
              >
                <Settings2 aria-hidden="true" />
                Ubah pengaturan
              </Button>
            ) : null}
            {locked ? (
              <Button type="button" variant="secondary" onClick={() => setConfirmDuplicate(true)}>
                <Copy aria-hidden="true" />
                Duplikat
              </Button>
            ) : null}
            <Button asChild variant="secondary">
              <Link to="/guru/room/$id/pratinjau" params={{ id }}>
                <Eye aria-hidden="true" />
                Pratinjau
              </Link>
            </Button>
            <ExportQuestionsControl
              room={room}
              questions={items}
              beforeOpen={async () => {
                const editor = editorRef.current;
                return !editor || !editor.isDirty() || editor.save();
              }}
            />
            {ai.button}
            {isDraft ? (
              <div className={ai.waiting ? "opacity-60" : undefined} {...waitingProps}>
                <ActivateRoomControl
                  room={room}
                  questionCount={items.length}
                  allKeyed={readiness.ready}
                  onProblems={setProblems}
                  beforeOpen={async () => {
                    const editor = editorRef.current;
                    return !editor || !editor.isDirty() || editor.save();
                  }}
                />
              </div>
            ) : (
              <Button asChild>
                <Link to="/guru/room/$id" params={{ id }}>
                  {room.status === "active" ? "Pantau room" : "Lihat rekap"}
                </Link>
              </Button>
            )}
          </>
        }
      />

      {locked ? (
        <Banner variant="info">{isDraft ? ONCE_ACTIVE_MESSAGE : LOCKED_MESSAGE}</Banner>
      ) : null}
      {ai.panel}
      <ActivationProblems
        problems={problems}
        onOpenQuestion={openQuestion}
        onAddQuestion={() => void go(NEW_QUESTION)}
        onDismiss={() => setProblems([])}
      />
      {!locked && problems.length === 0 && items.length > 0 ? (
        readiness.ready ? (
          <Banner variant="success" title={`Semua ${items.length} soal sudah punya kunci jawaban`}>
            Room siap diaktifkan. Setelah aktif, soal terkunci dan tidak bisa diubah.
          </Banner>
        ) : (
          <Banner
            variant="warning"
            title={`${readiness.missingKey.length} soal belum punya kunci jawaban`}
          >
            Soal nomor {readiness.missingKey.join(", ")} perlu kunci jawaban sebelum room
            diaktifkan.
          </Banner>
        )
      ) : null}
      {listError ? <Banner variant="warning">{listError}</Banner> : null}

      {questions.isPending ? (
        <p className="text-sm text-text-muted" aria-live="polite">
          Memuat soal…
        </p>
      ) : questions.isError ? (
        <Banner variant="warning">{errorMessage(questions.error)}</Banner>
      ) : (
        <div
          className={cn(
            "grid items-start gap-4 lg:grid-cols-[18rem_minmax(0,1fr)]",
            ai.waiting && "opacity-60",
          )}
          {...waitingProps}
        >
          <div className="hidden lg:block">
            <QuestionList
              items={items}
              selectedId={current}
              onSelect={(qid) => void go(qid)}
              locked={locked}
              busy={saving}
              maxQuestions={maxQuestions}
              highlightId={highlightId ?? null}
              onAdd={() => void go(NEW_QUESTION)}
              onReorder={(next) => {
                setListError(undefined);
                reorder.mutate(
                  { question_ids: next },
                  {
                    onSuccess: () => setLastSaved(Date.now()),
                    onError: (err) => setListError(errorMessage(err)),
                  },
                );
              }}
            />
          </div>
          <div className="lg:hidden">
            <QuestionNumberGrid
              items={items}
              selectedId={current}
              onSelect={(qid) => void go(qid)}
              onAdd={() => void go(NEW_QUESTION)}
              locked={locked}
              maxQuestions={maxQuestions}
            />
          </div>

          <div className="flex min-w-0 flex-col gap-3">
            {formError ? <Banner variant="warning">{formError}</Banner> : null}
            {current === null ? (
              <p className="rounded-lg border border-border bg-surface p-6 text-sm text-text-muted">
                Belum ada soal di room ini.
              </p>
            ) : (
              <QuestionEditor
                key={current}
                ref={editorRef}
                value={question}
                number={isNew ? items.length + 1 : index + 1}
                total={isNew ? items.length + 1 : items.length}
                maxOptions={data?.max_options ?? 5}
                locked={locked}
                submitting={create.isPending || update.isPending}
                serverErrors={serverErrors}
                upload={(file) => upload.mutateAsync(file)}
                onSubmit={submitQuestion}
                onDelete={
                  isNew
                    ? items.length > 0
                      ? () => setSelected(items[items.length - 1]?.id ?? null)
                      : undefined
                    : () => setDeleting({ id: question?.id ?? "", number: index + 1 })
                }
                onPrev={prevId ? () => void go(prevId) : undefined}
                onNext={nextId ? () => void go(nextId) : undefined}
                onMoveUp={!isNew && index > 0 ? () => move(-1) : undefined}
                onMoveDown={
                  !isNew && index >= 0 && index < items.length - 1 ? () => move(1) : undefined
                }
              />
            )}
          </div>
        </div>
      )}

      {ai.dialogs}

      <ConfirmDialog
        open={deleting !== null}
        onOpenChange={(open) => !open && setDeleting(null)}
        title={deleting ? `Hapus soal ${deleting.number}?` : "Hapus soal?"}
        description="Soal dan opsinya dihapus; nomor soal lain dirapatkan."
        confirmLabel="Hapus"
        destructive
        processing={remove.isPending}
        onConfirm={() => {
          if (!deleting) return;
          const target = deleting;
          remove.mutate(target.id, {
            onSuccess: () => {
              toast({ title: `Soal ${target.number} dihapus`, variant: "success" });
              setDeleting(null);
              setSelected(null);
              setLastSaved(Date.now());
            },
            onError: (err) => {
              setDeleting(null);
              setListError(
                err instanceof ApiError && err.code === "ROOM_LOCKED"
                  ? LOCKED_MESSAGE
                  : errorMessage(err),
              );
            },
          });
        }}
      />

      <ConfirmDialog
        open={confirmDuplicate}
        onOpenChange={(open) => !open && setConfirmDuplicate(false)}
        title="Duplikat room?"
        description="Pengaturan, kelas sasaran, dan semua soal disalin ke room Draf baru dengan Room ID baru. Room ini tidak berubah."
        confirmLabel="Duplikat"
        processing={duplicate.isPending}
        onConfirm={() =>
          duplicate.mutate(id, {
            onSuccess: (copy) => {
              setConfirmDuplicate(false);
              toast({
                title: "Room disalin",
                description: `Draf baru dengan Room ID ${copy.code}.`,
                variant: "success",
              });
              void navigate({ to: "/guru/room/$id/soal", params: { id: copy.id }, search: {} });
            },
            onError: (err) => {
              setConfirmDuplicate(false);
              toast({
                title: "Gagal menduplikat room",
                description: errorMessage(err),
                variant: "error",
              });
            },
          })
        }
      />

      <Dialog
        open={editing}
        onOpenChange={(open) => {
          if (updateRoom.isPending) return;
          setEditing(open);
          if (!open) {
            setSettingsErrors({});
            setSettingsError(undefined);
          }
        }}
      >
        <DialogContent size="lg" hideClose={updateRoom.isPending}>
          <DialogHeader>
            <DialogTitle>Ubah pengaturan room</DialogTitle>
            <DialogDescription>
              Room ID tidak berubah. Pengaturan hanya bisa diubah selama Draf.
            </DialogDescription>
          </DialogHeader>
          {settingsError ? <Banner variant="warning">{settingsError}</Banner> : null}
          {editing ? (
            <RoomForm
              assignments={assignments.data?.items ?? []}
              initial={room}
              submitting={updateRoom.isPending}
              serverErrors={settingsErrors}
              onCancel={() => setEditing(false)}
              onSubmit={(body) => {
                setSettingsErrors({});
                setSettingsError(undefined);
                updateRoom.mutate(
                  { id, body },
                  {
                    onSuccess: () => {
                      toast({ title: "Pengaturan room disimpan", variant: "success" });
                      setEditing(false);
                    },
                    onError: (err) => {
                      if (err instanceof ApiError && err.code === "VALIDATION_ERROR") {
                        const fe = fieldErrors(err);
                        setSettingsErrors(fe);
                        if (Object.keys(fe).length === 0) setSettingsError(err.message);
                      } else {
                        setSettingsError(errorMessage(err));
                      }
                    },
                  },
                );
              }}
            />
          ) : null}
        </DialogContent>
      </Dialog>
    </>
  );
}
