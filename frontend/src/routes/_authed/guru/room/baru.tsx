import { useQuery } from "@tanstack/react-query";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { useState } from "react";

import { ApiError, errorMessage } from "@/api/client";
import { CreateRoomSteps } from "@/components/teacher/CreateRoomSteps";
import { PageHead } from "@/components/teacher/PageHead";
import { RoomForm } from "@/components/teacher/RoomForm";
import { Banner } from "@/components/ui/banner";
import { useToast } from "@/components/ui/toast";
import { fieldErrors } from "@/lib/admin/errors";
import { usePageTitle } from "@/lib/branding/BrandingProvider";
import { assignmentsQueryOptions, useCreateRoom } from "@/lib/teacher";

export const Route = createFileRoute("/_authed/guru/room/baru")({
  component: NewRoomPage,
});

function NewRoomPage() {
  usePageTitle("Buat Room");
  const navigate = useNavigate();
  const { toast } = useToast();
  const assignments = useQuery(assignmentsQueryOptions);
  const create = useCreateRoom();
  const [serverErrors, setServerErrors] = useState<Record<string, string>>({});
  const [formError, setFormError] = useState<string | undefined>();

  return (
    <>
      <PageHead
        title="Buat Room"
        crumbs={[{ label: "Daftar Room", to: "/guru/room" }, { label: "Buat Room" }]}
        description="Isi detail ujian. Soal ditulis di langkah berikutnya."
      />
      <div className="grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_20rem]">
        <section
          aria-labelledby="room-detail-title"
          className="flex flex-col gap-5 rounded-lg border border-border bg-surface p-4 shadow-card sm:p-6"
        >
          <h2 id="room-detail-title" className="text-lg font-semibold text-text">
            Detail ujian
          </h2>
          {formError ? <Banner variant="warning">{formError}</Banner> : null}
          {assignments.isPending ? (
            <p className="text-sm text-text-muted" aria-live="polite">
              Memuat mata pelajaran…
            </p>
          ) : (
            <RoomForm
              assignments={assignments.data?.items ?? []}
              submitting={create.isPending}
              serverErrors={serverErrors}
              onCancel={() => void navigate({ to: "/guru/room" })}
              onSubmit={(body) => {
                setServerErrors({});
                setFormError(undefined);
                create.mutate(body, {
                  onSuccess: (room) => {
                    toast({
                      title: `Room ${room.title} dibuat`,
                      description: `Room ID ${room.code}. Sekarang tulis soalnya.`,
                      variant: "success",
                    });
                    void navigate({ to: "/guru/room/$id/soal", params: { id: room.id } });
                  },
                  onError: (err) => {
                    if (err instanceof ApiError && err.code === "VALIDATION_ERROR") {
                      const fe = fieldErrors(err);
                      setServerErrors(fe);
                      if (Object.keys(fe).length === 0) setFormError(err.message);
                    } else {
                      setFormError(errorMessage(err));
                    }
                  },
                });
              }}
            />
          )}
        </section>
        <CreateRoomSteps current={1} />
      </div>
    </>
  );
}
