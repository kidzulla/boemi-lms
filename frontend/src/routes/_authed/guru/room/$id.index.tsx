import { createFileRoute } from "@tanstack/react-router";

import { RoomPage } from "@/components/teacher/RoomPage";

/**
 * Halaman room (desain 07/09): Aktif → tab Progres, Ditutup → tab Nilai,
 * Draf → dialihkan ke Tulis Soal.
 */
export const Route = createFileRoute("/_authed/guru/room/$id/")({
  component: function RoomIndexPage() {
    const { id } = Route.useParams();
    return <RoomPage roomId={id} />;
  },
});
