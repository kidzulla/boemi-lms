import { useQuery } from "@tanstack/react-query";
import { Link, createFileRoute } from "@tanstack/react-router";
import { Plus } from "lucide-react";
import { useEffect, useMemo, useState } from "react";

import type { RoomStatus } from "@/api/client";
import { MonitorModeBanner } from "@/components/teacher/MonitorModeBanner";
import { PageHead } from "@/components/teacher/PageHead";
import { RoomList } from "@/components/teacher/RoomList";
import { Banner } from "@/components/ui/banner";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { FilterChips } from "@/components/ui/filter-chips";
import { Pagination } from "@/components/ui/pagination";
import { Select } from "@/components/ui/select";
import { StatCard } from "@/components/ui/stat-card";
import { usePageTitle } from "@/lib/branding/BrandingProvider";
import { errorMessage } from "@/api/client";
import { assignmentsQueryOptions, formatScore, roomsQueryOptions } from "@/lib/teacher";

export const Route = createFileRoute("/_authed/guru/room/")({
  component: RoomsPage,
});

type Filter = "all" | RoomStatus;
const PER_PAGE = 20;
const ALL_SUBJECTS = "__all__";
/** Rata-rata kartu "Ditutup" dihitung dari maksimal 100 room ditutup terbaru. */
const CLOSED_SAMPLE = 100;

/** Rata-rata dari rata-rata tiap room ditutup yang sudah punya nilai. */
function meanOfAverages(items: { average_score?: number | null }[]): number | null {
  const scores = items.flatMap((r) => (r.average_score == null ? [] : [r.average_score]));
  if (scores.length === 0) return null;
  return Math.round((scores.reduce((a, b) => a + b, 0) / scores.length) * 10) / 10;
}

function RoomsPage() {
  usePageTitle("Daftar Room");
  const [filter, setFilter] = useState<Filter>("all");
  const [subject, setSubject] = useState<string>(ALL_SUBJECTS);
  const [page, setPage] = useState(1);
  useEffect(() => setPage(1), [filter, subject]);

  const assignments = useQuery(assignmentsQueryOptions);
  const list = useQuery(
    roomsQueryOptions({
      status: filter === "all" ? undefined : filter,
      subject_id: subject === ALL_SUBJECTS ? undefined : subject,
      page,
      per_page: PER_PAGE,
    }),
  );
  // Kartu ringkasan: jumlah per status tanpa filter (meta.total), rata-rata room ditutup.
  const activeCount = useQuery(roomsQueryOptions({ status: "active", per_page: 1 }));
  const draftCount = useQuery(roomsQueryOptions({ status: "draft", per_page: 1 }));
  const closed = useQuery(roomsQueryOptions({ status: "closed", per_page: CLOSED_SAMPLE }));

  const subjectOptions = useMemo(
    () => [
      { value: ALL_SUBJECTS, label: "Semua" },
      ...(assignments.data?.items ?? []).map((a) => ({
        value: a.subject.id,
        label: a.subject.name,
      })),
    ],
    [assignments.data],
  );

  const filtered = filter !== "all" || subject !== ALL_SUBJECTS;
  const newRoomButton = (
    <Button asChild>
      <Link to="/guru/room/baru">
        <Plus aria-hidden="true" />
        Buat Room
      </Link>
    </Button>
  );

  return (
    <>
      <PageHead
        title="Daftar Room"
        description="Semua room ujian milikmu di semester ini."
        actions={newRoomButton}
      />

      <MonitorModeBanner />

      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <StatCard
          label="Room aktif"
          loading={activeCount.isPending}
          value={activeCount.data?.meta.total ?? 0}
        />
        <StatCard
          label="Draf"
          loading={draftCount.isPending}
          value={draftCount.data?.meta.total ?? 0}
        />
        <StatCard label="Ditutup" loading={closed.isPending} value={closed.data?.meta.total ?? 0} />
        <StatCard
          label="Rata-rata nilai (ditutup)"
          loading={closed.isPending}
          value={formatScore(meanOfAverages(closed.data?.items ?? []))}
        />
      </div>

      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <FilterChips<Filter>
          label="Filter status"
          value={filter}
          onChange={setFilter}
          options={[
            { value: "all", label: "Semua" },
            { value: "draft", label: "Draf" },
            { value: "active", label: "Aktif" },
            { value: "closed", label: "Ditutup" },
          ]}
        />
        <Select
          id="room-subject-filter"
          label="Mata pelajaran"
          value={subject}
          onValueChange={setSubject}
          options={subjectOptions}
          className="sm:w-80 sm:flex-row sm:items-center sm:gap-2 [&>label]:shrink-0 [&>label]:whitespace-nowrap"
        />
      </div>

      {list.isError ? <Banner variant="warning">{errorMessage(list.error)}</Banner> : null}

      <RoomList
        rooms={list.data?.items ?? []}
        loading={list.isPending}
        empty={
          <EmptyState
            title={filtered ? "Tidak ada room yang cocok" : "Belum ada room"}
            description={
              filtered
                ? "Ubah filter status atau mata pelajaran."
                : "Buat room pertama, tulis soalnya, lalu bagikan Room ID ke siswa."
            }
            action={filtered ? undefined : newRoomButton}
          />
        }
      />
      {list.data && list.data.meta.total > PER_PAGE ? (
        <Pagination
          page={page}
          perPage={PER_PAGE}
          total={list.data.meta.total}
          itemLabel="room"
          onPageChange={setPage}
        />
      ) : null}
    </>
  );
}
