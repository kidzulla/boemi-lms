import { useQuery } from "@tanstack/react-query";
import { Link, createFileRoute } from "@tanstack/react-router";

import { ApiError, errorMessage } from "@/api/client";
import { ResultCard } from "@/components/student/ResultCard";
import { StudentShell } from "@/components/student/StudentShell";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { usePageTitle } from "@/lib/branding/BrandingProvider";
import { historyDetailQueryOptions } from "@/lib/student";

export const Route = createFileRoute("/_authed/siswa/riwayat/$roomId")({
  component: HistoryDetailPage,
});

export const HISTORY_NOT_FOUND_TITLE = "Riwayat ujian tidak ditemukan";

/** Detail hasil (FR-38, `/siswa/riwayat/:roomId`; desain DetailHasil): nilai hanya bila room Ditutup. */
function HistoryDetailPage() {
  const { roomId } = Route.useParams();
  const { me } = Route.useRouteContext();
  const detail = useQuery(historyDetailQueryOptions(roomId));
  usePageTitle(detail.data ? detail.data.title : "Hasil ujian");

  return (
    <StudentShell me={me} back={{ label: "Riwayat Ujian" }} width="narrow">
      {detail.isPending ? (
        <p className="text-sm text-text-muted" aria-live="polite" aria-busy="true">
          Memuat hasil ujian…
        </p>
      ) : detail.isError || !detail.data ? (
        <EmptyState
          title={
            detail.error instanceof ApiError && detail.error.status === 404
              ? HISTORY_NOT_FOUND_TITLE
              : errorMessage(detail.error)
          }
          action={
            <Button asChild variant="secondary">
              <Link to="/siswa">Kembali ke beranda</Link>
            </Button>
          }
        />
      ) : (
        <ResultCard detail={detail.data} />
      )}
    </StudentShell>
  );
}
