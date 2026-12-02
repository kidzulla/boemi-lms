import { useQuery } from "@tanstack/react-query";
import { Link, createFileRoute } from "@tanstack/react-router";
import { ArrowLeft } from "lucide-react";
import { useState } from "react";

import { errorMessage, type RoomProblem } from "@/api/client";
import { ActivateRoomControl } from "@/components/teacher/ActivateRoomControl";
import { ActivationProblems } from "@/components/teacher/ActivationProblems";
import { PreviewExam, PreviewOpening } from "@/components/teacher/ExamPreview";
import { PageHead } from "@/components/teacher/PageHead";
import { Banner } from "@/components/ui/banner";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { useToast } from "@/components/ui/toast";
import { usePageTitle } from "@/lib/branding/BrandingProvider";
import {
  previewQueryOptions,
  questionReadiness,
  questionsQueryOptions,
  roomQueryOptions,
} from "@/lib/teacher";
import { cn } from "@/lib/utils";

export const Route = createFileRoute("/_authed/guru/room/$id/pratinjau")({
  component: PreviewPage,
});

type View = "opening" | "exam";

function PreviewPage() {
  const { id } = Route.useParams();
  const { me } = Route.useRouteContext();
  const navigate = Route.useNavigate();
  const { toast } = useToast();
  const preview = useQuery(previewQueryOptions(id));
  const room = useQuery(roomQueryOptions(id));
  const questions = useQuery({
    ...questionsQueryOptions(id),
    enabled: room.data?.status === "draft",
  });
  const [view, setView] = useState<View>("opening");
  const [problems, setProblems] = useState<RoomProblem[]>([]);
  usePageTitle(preview.data ? `Pratinjau · ${preview.data.room.title}` : "Pratinjau");

  if (preview.isPending) {
    return (
      <p className="text-sm text-text-muted" aria-live="polite">
        Memuat pratinjau…
      </p>
    );
  }
  if (preview.isError || !preview.data) {
    return <Banner variant="warning">{errorMessage(preview.error)}</Banner>;
  }
  const data = preview.data;
  const readiness = questionReadiness(questions.data?.items ?? []);

  const chip = (key: View, label: string) => (
    <button
      type="button"
      role="tab"
      id={`preview-tab-${key}`}
      aria-selected={view === key}
      aria-controls="preview-panel"
      onClick={() => setView(key)}
      className={cn(
        "inline-flex h-10 items-center rounded-md border px-3 text-sm font-medium transition-colors",
        view === key
          ? "border-primary-600 bg-primary-50 text-primary-700"
          : "border-border bg-surface text-text hover:bg-surface-muted",
      )}
    >
      {label}
    </button>
  );

  return (
    <>
      <PageHead
        title="Pratinjau"
        crumbs={[
          { label: "Daftar Room", to: "/guru/room" },
          { label: data.room.title, to: "/guru/room/$id/soal", params: { id } },
          { label: "Pratinjau" },
        ]}
        actions={
          <>
            <Button asChild variant="secondary">
              <Link to="/guru/room/$id/soal" params={{ id }} search={{}}>
                <ArrowLeft aria-hidden="true" />
                Kembali ke editor
              </Link>
            </Button>
            {room.data?.status === "draft" ? (
              <ActivateRoomControl
                room={room.data}
                questionCount={questions.data?.items.length ?? data.questions.length}
                allKeyed={readiness.ready}
                onProblems={setProblems}
              />
            ) : null}
          </>
        }
      />

      <ActivationProblems
        problems={problems}
        onOpenQuestion={(p) =>
          void navigate({
            to: "/guru/room/$id/soal",
            params: { id },
            search: p.question_id ? { soal: p.question_id } : {},
          })
        }
        onAddQuestion={() =>
          void navigate({ to: "/guru/room/$id/soal", params: { id }, search: {} })
        }
        onDismiss={() => setProblems([])}
      />

      <Banner variant="info" title="Tampilan seperti yang dilihat siswa">
        Jawaban di pratinjau tidak disimpan, timer tidak berjalan, dan mode fokus tidak aktif. Kunci
        jawaban tidak pernah dikirim ke perangkat siswa.
        {data.room.shuffle_questions || data.room.shuffle_options
          ? " Urutan soal/opsi diacak per siswa saat ujian dimulai."
          : ""}
      </Banner>

      <div role="tablist" aria-label="Halaman yang dipratinjau" className="flex flex-wrap gap-2">
        {chip("opening", "1. Halaman pembukaan")}
        {chip("exam", "2. Pengerjaan soal")}
      </div>

      <div id="preview-panel" role="tabpanel" aria-labelledby={`preview-tab-${view}`}>
        {view === "opening" ? (
          <PreviewOpening
            room={data.room}
            teacherName={me.full_name}
            onStart={() => setView("exam")}
          />
        ) : data.questions.length === 0 ? (
          <EmptyState
            title="Belum ada soal"
            description="Tambahkan soal dulu di editor."
            action={
              <Button asChild variant="secondary">
                <Link to="/guru/room/$id/soal" params={{ id }} search={{}}>
                  Tulis soal
                </Link>
              </Button>
            }
          />
        ) : (
          <PreviewExam
            preview={data}
            onSubmitAttempt={() =>
              toast({
                title: "Pratinjau tidak mengirim jawaban",
                description: "Di ujian sungguhan, siswa melihat konfirmasi Kirim Jawaban.",
                variant: "info",
              })
            }
          />
        )}
      </div>
    </>
  );
}
