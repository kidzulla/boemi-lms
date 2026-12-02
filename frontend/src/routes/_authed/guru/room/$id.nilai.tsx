import { createFileRoute } from "@tanstack/react-router";

import { RoomPage } from "@/components/teacher/RoomPage";

/** Tab Nilai halaman room (desain 07 & 09; FR-32–FR-35), route sendiri. */
export const Route = createFileRoute("/_authed/guru/room/$id/nilai")({
  component: function RoomResultsPage() {
    const { id } = Route.useParams();
    return <RoomPage roomId={id} tab="nilai" />;
  },
});
