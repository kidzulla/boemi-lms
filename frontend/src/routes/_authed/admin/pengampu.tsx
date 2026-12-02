import { useQuery } from "@tanstack/react-query";
import { Link, createFileRoute, useNavigate } from "@tanstack/react-router";
import { useEffect, useMemo, useState } from "react";

import { errorMessage, type ClassAssignment } from "@/api/client";
import { PageHeader } from "@/components/admin/PageHeader";
import { Banner } from "@/components/ui/banner";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { EmptyState } from "@/components/ui/empty-state";
import { Select } from "@/components/ui/select";
import { StatusBadge } from "@/components/ui/status-badge";
import { useToast } from "@/components/ui/toast";
import { useReplaceAssignments } from "@/lib/admin/hooks";
import { subjectsQueryOptions, teachingQueryOptions } from "@/lib/admin/queries";
import { usePageTitle } from "@/lib/branding/BrandingProvider";
import { cn } from "@/lib/utils";

export const Route = createFileRoute("/_authed/admin/pengampu")({
  validateSearch: (search: Record<string, unknown>): { subject?: string } => ({
    subject:
      typeof search.subject === "string" && search.subject !== "" ? search.subject : undefined,
  }),
  component: AssignmentsPage,
});

/** Guru terpilih per kelas: `teacher_ids[0]` yang diedit, sisanya dipertahankan saat simpan. */
type Draft = Record<string, string[]>;

function toDraft(classes: ClassAssignment[]): Draft {
  const d: Draft = {};
  for (const c of classes) d[c.class_id] = [...c.teacher_ids];
  return d;
}

function AssignmentsPage() {
  usePageTitle("Guru pengampu");
  const { toast } = useToast();
  const navigate = useNavigate();
  const { subject: subjectParam } = Route.useSearch();

  const subjects = useQuery(subjectsQueryOptions({ status: "active", per_page: 100 }));
  const subjectItems = subjects.data?.items ?? [];
  const selectedId =
    subjectParam && subjectItems.some((s) => s.id === subjectParam)
      ? subjectParam
      : subjectItems[0]?.id;

  const teaching = useQuery({
    ...teachingQueryOptions(selectedId ?? ""),
    enabled: Boolean(selectedId),
  });
  const replace = useReplaceAssignments();

  const [draft, setDraft] = useState<Draft>({});
  const [applyOpen, setApplyOpen] = useState(false);
  const [applyTeacher, setApplyTeacher] = useState<string | undefined>();

  const serverDraft = useMemo(() => toDraft(teaching.data?.classes ?? []), [teaching.data]);
  useEffect(() => setDraft(serverDraft), [serverDraft]);

  const classes = teaching.data?.classes ?? [];
  const teachers = teaching.data?.teachers ?? [];
  const teacherOptions = teachers.map((t) => ({ value: t.id, label: t.full_name }));
  const subjectName =
    teaching.data?.subject.name ?? subjectItems.find((s) => s.id === selectedId)?.name ?? "";

  const dirty = classes.some((c) => (draft[c.class_id] ?? [])[0] !== serverDraft[c.class_id]?.[0]);
  const filled = classes.filter((c) => (draft[c.class_id] ?? []).length > 0).length;
  const hasEmpty = classes.length > 0 && filled < classes.length;

  const setTeacher = (classId: string, teacherId: string) =>
    setDraft((d) => {
      const rest = (d[classId] ?? []).slice(1).filter((id) => id !== teacherId);
      return { ...d, [classId]: [teacherId, ...rest] };
    });

  const applyToAll = () => {
    if (!applyTeacher) return;
    setDraft((d) => {
      const next: Draft = {};
      for (const c of classes) {
        const rest = (d[c.class_id] ?? []).slice(1).filter((id) => id !== applyTeacher);
        next[c.class_id] = [applyTeacher, ...rest];
      }
      return next;
    });
    setApplyOpen(false);
  };

  const save = () => {
    if (!selectedId) return;
    replace.mutate(
      {
        subject_id: selectedId,
        assignments: classes.map((c) => ({
          class_id: c.class_id,
          teacher_ids: draft[c.class_id] ?? [],
        })),
      },
      {
        onSuccess: () => toast({ title: `Pengampu ${subjectName} disimpan`, variant: "success" }),
        onError: (err) => toast({ title: errorMessage(err), variant: "error" }),
      },
    );
  };

  const selectSubject = (id: string) =>
    void navigate({ to: "/admin/pengampu", search: { subject: id }, replace: true });

  return (
    <>
      <PageHeader
        title="Guru pengampu"
        description="Tetapkan guru untuk tiap mata pelajaran dan kelas. Satu kelas bisa diampu lebih dari satu guru."
        actions={
          <Button type="button" disabled={!dirty} loading={replace.isPending} onClick={save}>
            Simpan pengampu
          </Button>
        }
      />

      {subjects.isSuccess && subjectItems.length === 0 ? (
        <div className="rounded-lg bg-surface shadow-card">
          <EmptyState
            title="Belum ada mata pelajaran aktif"
            description="Guru pengampu ditetapkan per mata pelajaran. Buat mata pelajaran dulu."
            action={
              <Button asChild>
                <Link to="/admin/mapel">Ke mata pelajaran</Link>
              </Button>
            }
          />
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-[minmax(220px,260px)_minmax(0,1fr)]">
          <section
            aria-labelledby="subject-list-title"
            className="rounded-lg bg-surface p-3 shadow-card"
          >
            <h2 id="subject-list-title" className="px-2 pb-2 text-sm font-semibold text-text">
              Mata pelajaran
            </h2>
            {subjects.isPending ? (
              <p className="px-2 text-sm text-text-muted">Memuat…</p>
            ) : (
              <ul className="flex flex-col gap-1">
                {subjectItems.map((s) => {
                  const empty = s.classes_total - s.classes_assigned;
                  const pressed = s.id === selectedId;
                  return (
                    <li key={s.id}>
                      <button
                        type="button"
                        aria-pressed={pressed}
                        onClick={() => selectSubject(s.id)}
                        className={cn(
                          "flex w-full items-center justify-between gap-2 rounded-md px-3 py-2 text-left text-sm",
                          pressed
                            ? "bg-primary-50 font-medium text-primary-700"
                            : "text-text hover:bg-surface-muted",
                        )}
                      >
                        <span className="truncate">{s.name}</span>
                        {s.classes_total === 0 ? null : empty > 0 ? (
                          <StatusBadge kind="warning">{empty} kosong</StatusBadge>
                        ) : (
                          <StatusBadge kind="active">Lengkap</StatusBadge>
                        )}
                      </button>
                    </li>
                  );
                })}
              </ul>
            )}
          </section>

          <section
            aria-labelledby="assignment-title"
            className="flex flex-col gap-4 rounded-lg bg-surface p-4 shadow-card"
          >
            {!selectedId || teaching.isPending ? (
              <p className="text-sm text-text-muted">Memuat…</p>
            ) : teaching.isError ? (
              <p role="alert" className="text-sm text-danger-600">
                {errorMessage(teaching.error)}
              </p>
            ) : classes.length === 0 ? (
              <EmptyState
                title="Belum ada kelas aktif"
                description="Pengampu ditetapkan per kelas. Buat kelas dulu."
                action={
                  <Button asChild>
                    <Link to="/admin/kelas">Ke kelas</Link>
                  </Button>
                }
              />
            ) : (
              <>
                <div className="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
                  <div>
                    <h2 id="assignment-title" className="text-lg font-semibold text-text">
                      {subjectName}
                    </h2>
                    <p className="text-sm text-text-muted">
                      {filled} dari {classes.length} kelas sudah punya pengampu
                    </p>
                  </div>
                  <Button
                    type="button"
                    variant="secondary"
                    size="sm"
                    disabled={teachers.length === 0}
                    onClick={() => {
                      setApplyTeacher(teachers[0]?.id);
                      setApplyOpen(true);
                    }}
                  >
                    Terapkan satu guru ke semua kelas
                  </Button>
                </div>

                {teachers.length === 0 ? (
                  <Banner
                    variant="warning"
                    action={
                      <Button asChild size="sm" variant="secondary">
                        <Link to="/admin/guru" search={{ tambah: "1" }}>
                          Tambah guru
                        </Link>
                      </Button>
                    }
                  >
                    Belum ada akun guru aktif. Tambahkan guru dulu sebelum menetapkan pengampu.
                  </Banner>
                ) : hasEmpty ? (
                  <Banner variant="warning">
                    Kelas tanpa pengampu tidak bisa dipilih guru saat membuat room {subjectName}.
                  </Banner>
                ) : null}

                <div className="relative overflow-x-auto rounded-lg border border-border">
                  <table className="w-full min-w-2xl table-fixed border-collapse text-sm">
                    <caption className="sr-only">Pengampu {subjectName} per kelas</caption>
                    <colgroup>
                      <col className="w-48" />
                      <col />
                      <col className="w-56" />
                    </colgroup>
                    <thead className="bg-surface-muted text-left text-xs uppercase tracking-wide text-text-muted">
                      <tr>
                        <th scope="col" className="h-10 px-3 font-medium">
                          Kelas
                        </th>
                        <th scope="col" className="h-10 px-3 font-medium">
                          Guru pengampu
                        </th>
                        <th scope="col" className="h-10 px-3 font-medium">
                          Status
                        </th>
                      </tr>
                    </thead>
                    <tbody>
                      {classes.map((c) => {
                        const current = draft[c.class_id]?.[0];
                        const extra = (draft[c.class_id]?.length ?? 0) - 1;
                        return (
                          <tr key={c.class_id} className="border-t border-border">
                            <td className="h-12 px-3 align-middle font-medium text-text">
                              {c.class_name}
                              <span className="ml-1 text-xs font-normal text-text-muted">
                                {c.academic_year}
                              </span>
                            </td>
                            <td className="px-3 py-2 align-middle">
                              <Select
                                id={`assign-${c.class_id}`}
                                label={`Guru ${subjectName} kelas ${c.class_name}`}
                                hideLabel
                                value={current}
                                onValueChange={(v) => setTeacher(c.class_id, v)}
                                options={teacherOptions}
                                placeholder="Pilih guru"
                                disabled={teachers.length === 0}
                                className="min-w-56"
                                hint={
                                  extra > 0 ? `+${extra} guru lain tetap dipertahankan` : undefined
                                }
                              />
                            </td>
                            <td className="px-3 align-middle">
                              {current ? (
                                <StatusBadge kind="active">Terisi</StatusBadge>
                              ) : (
                                <StatusBadge kind="warning">Belum ada pengampu</StatusBadge>
                              )}
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              </>
            )}
          </section>
        </div>
      )}

      <Dialog open={applyOpen} onOpenChange={setApplyOpen}>
        <DialogContent size="sm">
          <DialogHeader>
            <DialogTitle>Terapkan satu guru ke semua kelas</DialogTitle>
            <DialogDescription>
              Guru ini menjadi pengampu {subjectName} di {classes.length} kelas. Simpan pengampu
              untuk menerapkannya.
            </DialogDescription>
          </DialogHeader>
          <Select
            id="apply-teacher"
            label="Guru"
            value={applyTeacher}
            onValueChange={setApplyTeacher}
            options={teacherOptions}
            placeholder="Pilih guru"
          />
          <DialogFooter>
            <Button type="button" variant="secondary" onClick={() => setApplyOpen(false)}>
              Batal
            </Button>
            <Button type="button" disabled={!applyTeacher} onClick={applyToAll}>
              Terapkan
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  );
}
