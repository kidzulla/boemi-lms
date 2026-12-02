import { useQuery } from "@tanstack/react-query";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { useCallback, useMemo } from "react";

import { MonitorDashboard } from "@/components/monitor/MonitorDashboard";
import { OwnRoomLink } from "@/components/teacher/OwnRoomLink";
import { usePageTitle } from "@/lib/branding/BrandingProvider";
import { useAlertSound } from "@/lib/monitor";
import { isRoomCodeShape, normalizeRoomCode } from "@/lib/student/room-code";
import { roomsQueryOptions } from "@/lib/teacher";

interface TeacherMonitorSearch {
  /** `/guru/pengawas?room=KODE` langsung menambah room ini (pola `/pengawas`). */
  room?: string;
}

/** Batas `per_page` daftar room guru (server memotong ke 100). */
const OWN_ROOMS_PAGE = 100;

/**
 * Mode pengawas guru (S12, FR-63, ADR-15): dashboard pengawas yang sama
 * (`MonitorDashboard`) di dalam `TeacherShell`. Room milik guru ini diberi
 * tanda "Room milikmu · Buka halaman room".
 */
export const Route = createFileRoute("/_authed/guru/pengawas")({
  validateSearch: (search: Record<string, unknown>): TeacherMonitorSearch => {
    const room = typeof search.room === "string" ? normalizeRoomCode(search.room) : "";
    return { room: isRoomCodeShape(room) ? room : undefined };
  },
  component: TeacherMonitorPage,
});

function TeacherMonitorPage() {
  usePageTitle("Mode pengawas");
  const { me } = Route.useRouteContext();
  const { room } = Route.useSearch();
  const navigate = useNavigate();
  const sound = useAlertSound();
  // Room ID → id room milik guru ini: room Aktif bisa ditambah, room ditutup
  // ≤ 24 jam masih tampil (urutan terakhir diubah, jadi yang baru ditutup di atas).
  const active = useQuery(roomsQueryOptions({ status: "active", per_page: OWN_ROOMS_PAGE }));
  const closed = useQuery(roomsQueryOptions({ status: "closed", per_page: OWN_ROOMS_PAGE }));
  const ownIds = useMemo(() => {
    const map: Record<string, string> = {};
    for (const r of [...(active.data?.items ?? []), ...(closed.data?.items ?? [])]) {
      map[r.code] = r.id;
    }
    return map;
  }, [active.data, closed.data]);
  const ownCodes = useMemo(() => Object.keys(ownIds), [ownIds]);
  const renderOwnRoomLink = useCallback(
    (code: string) => <OwnRoomLink roomId={ownIds[code]} />,
    [ownIds],
  );
  const clearRoomParam = useCallback(
    () => void navigate({ to: "/guru/pengawas", search: {}, replace: true }),
    [navigate],
  );

  return (
    <MonitorDashboard
      userId={me.id}
      heading="Mode pengawas"
      description="Awasi ujian guru lain lewat Room ID. Tampilannya sama dengan pengawas: tanpa nilai, NISN, jawaban, dan tanpa aksi ke siswa."
      sound={sound}
      initialCode={room}
      onInitialCodeHandled={clearRoomParam}
      ownCodes={ownCodes}
      renderOwnRoomLink={renderOwnRoomLink}
    />
  );
}
