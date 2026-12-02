import { useQuery } from "@tanstack/react-query";
import { Link, createFileRoute } from "@tanstack/react-router";
import { Check, Plus } from "lucide-react";

import type { SummaryResponse } from "@/api/client";
import { PageHeader } from "@/components/admin/PageHeader";
import { Banner } from "@/components/ui/banner";
import { Button } from "@/components/ui/button";
import { StatCard } from "@/components/ui/stat-card";
import { formatLongDate } from "@/lib/admin/format";
import { summaryQueryOptions } from "@/lib/admin/queries";
import { useBranding, usePageTitle } from "@/lib/branding/BrandingProvider";
import { cn } from "@/lib/utils";

export const Route = createFileRoute("/_authed/admin/")({
  component: DashboardPage,
});

interface ChecklistStep {
  title: string;
  caption: string;
  done: boolean;
  warning?: boolean;
  to: "/admin/profil-sekolah" | "/admin/kelas" | "/admin/guru" | "/admin/pengampu" | "/admin/siswa";
}

/** Urutan PRD 6A.1 (setelah setup & login). */
function buildChecklist(s: SummaryResponse): ChecklistStep[] {
  return [
    {
      title: "Profil dan tampilan sekolah",
      caption: "Nama, logo, warna utama",
      done: s.checklist.profile_done,
      to: "/admin/profil-sekolah",
    },
    {
      title: "Kelas dan mata pelajaran",
      caption: `${s.classes_active} kelas, ${s.subjects_active} mapel`,
      done: s.classes_active > 0 && s.subjects_active > 0,
      to: "/admin/kelas",
    },
    {
      title: "Akun guru",
      caption: `${s.teachers_active} guru aktif`,
      done: s.teachers_active > 0,
      to: "/admin/guru",
    },
    {
      title: "Guru pengampu",
      caption: `${s.checklist.classes_without_assignment} kelas belum punya pengampu`,
      done: s.checklist.classes_without_assignment === 0 && s.classes_active > 0,
      warning: s.checklist.classes_without_assignment > 0,
      to: "/admin/pengampu",
    },
    {
      title: "Akun siswa",
      caption: `${s.students_active} siswa aktif`,
      done: s.students_active > 0,
      to: "/admin/siswa",
    },
  ];
}

function DashboardPage() {
  usePageTitle("Dashboard");
  const branding = useBranding();
  const { me } = Route.useRouteContext();
  const summary = useQuery(summaryQueryOptions);
  const s = summary.data;
  const loading = summary.isPending;
  const schoolName = branding.name || me.school.name;
  const checklist = s ? buildChecklist(s) : [];
  const doneCount = checklist.filter((c) => c.done).length;

  return (
    <>
      <PageHeader
        title="Dashboard"
        description={`${schoolName} · ${formatLongDate(new Date())}`}
        actions={
          <>
            <Button asChild variant="secondary">
              <Link to="/admin/guru" search={{ tambah: "1" }}>
                <Plus aria-hidden="true" />
                Tambah guru
              </Link>
            </Button>
            <Button asChild>
              <Link to="/admin/siswa" search={{ tambah: "1" }}>
                <Plus aria-hidden="true" />
                Tambah siswa
              </Link>
            </Button>
          </>
        }
      />

      {summary.isError ? (
        <Banner variant="warning">Ringkasan tidak bisa dimuat. Muat ulang halaman.</Banner>
      ) : null}

      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-5">
        <StatCard
          label="Guru aktif"
          value={s?.teachers_active ?? 0}
          caption={`${s?.teachers_inactive ?? 0} akun nonaktif`}
          loading={loading}
        />
        <StatCard
          label="Siswa aktif"
          value={s?.students_active ?? 0}
          caption={`${s?.students_inactive ?? 0} akun nonaktif`}
          loading={loading}
        />
        <StatCard label="Pengawas aktif" value={s?.active_proctors ?? 0} loading={loading} />
        <StatCard
          label="Kelas"
          value={s?.classes_active ?? 0}
          caption={`${s?.classes_archived ?? 0} diarsipkan`}
          loading={loading}
        />
        <StatCard
          label="Room aktif sekarang"
          value={s?.active_rooms ?? 0}
          caption={`${s?.students_in_progress ?? 0} siswa sedang mengerjakan`}
          loading={loading}
        />
      </div>

      <section
        aria-labelledby="checklist-title"
        className="rounded-lg bg-surface p-4 shadow-card sm:p-6"
      >
        <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
          <h2 id="checklist-title" className="text-lg font-semibold text-text">
            Persiapan sekolah
          </h2>
          {s ? (
            <span className="rounded-sm bg-surface-muted px-2 py-0.5 text-xs font-medium text-text-muted">
              {doneCount} dari 5 selesai
            </span>
          ) : null}
        </div>
        {loading ? (
          <p className="text-sm text-text-muted">Memuat…</p>
        ) : (
          <ol className="flex flex-col divide-y divide-border">
            {checklist.map((step, i) => (
              <li key={step.title} className="flex items-center gap-4 py-3">
                <span
                  aria-hidden="true"
                  className={cn(
                    "flex size-8 shrink-0 items-center justify-center rounded-full text-sm font-semibold",
                    step.done
                      ? "bg-success-50 text-success-600"
                      : "bg-surface-muted text-text-muted",
                  )}
                >
                  {step.done ? <Check className="size-4" /> : i + 1}
                </span>
                <div className="min-w-0 flex-1">
                  <p className="text-sm font-medium text-text">
                    {step.title}
                    <span className="sr-only">{step.done ? " (selesai)" : " (belum selesai)"}</span>
                  </p>
                  <p
                    className={cn(
                      "text-sm",
                      step.warning && !step.done ? "text-warning-600" : "text-text-muted",
                    )}
                  >
                    {step.caption}
                  </p>
                </div>
                {step.done ? null : (
                  <Button asChild variant="secondary" size="sm">
                    <Link to={step.to}>Atur</Link>
                  </Button>
                )}
              </li>
            ))}
          </ol>
        )}
      </section>

      <Banner variant="info">Guru hanya bisa membuat room untuk kelas yang dia ampu.</Banner>
    </>
  );
}
