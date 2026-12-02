import { createFileRoute } from "@tanstack/react-router";

import { RoomPage } from "@/components/teacher/RoomPage";

/** Tab Progres halaman room (desain 07; FR-40), route sendiri supaya bisa di-bookmark. */
export const Route = createFileRoute("/_authed/guru/room/$id/progres")({
  component: function RoomProgressPage() {
    const { id } = Route.useParams();
    return <RoomPage roomId={id} tab="progres" />;
  },
});
