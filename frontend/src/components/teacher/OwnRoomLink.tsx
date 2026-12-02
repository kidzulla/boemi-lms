import { Link } from "@tanstack/react-router";

export interface OwnRoomLinkProps {
  /** Id room milik guru; `undefined` bila daftar room belum memuatnya. */
  roomId?: string;
}

/**
 * Tanda "Room milikmu · Buka halaman room" di kartu room mode pengawas guru
 * (S12, FR-63). Tanpa id, tautan menuju Daftar Room.
 */
export function OwnRoomLink({ roomId }: OwnRoomLinkProps) {
  const className = "text-xs font-medium text-primary-700 hover:underline";
  return roomId ? (
    <Link to="/guru/room/$id" params={{ id: roomId }} className={className}>
      Room milikmu · Buka halaman room
    </Link>
  ) : (
    <Link to="/guru/room" className={className}>
      Room milikmu · Buka halaman room
    </Link>
  );
}
