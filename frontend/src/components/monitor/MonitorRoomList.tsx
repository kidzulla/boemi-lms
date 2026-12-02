import { ChevronDown, ChevronUp, Lock, Plus, X } from "lucide-react";
import { useId, useState, type ReactNode } from "react";

import type { MonitorRoom } from "@/api/client";
import { Button } from "@/components/ui/button";
import { closedRoomNote } from "@/lib/monitor";
import { cn } from "@/lib/utils";
import { TruncatedText } from "./monitor-cells";

/** Satu kartu room; `title = null` selama snapshot pertama belum datang. */
export type MonitorRoomCard = Pick<
  MonitorRoom,
  "code" | "title" | "status" | "closed_at" | "entered_count"
> & {
  /** Mode pengawas guru (S12, FR-63): room milik guru yang sedang memantau. */
  own?: boolean;
};

export interface MonitorRoomListProps {
  rooms: MonitorRoomCard[];
  onRemove: (code: string) => void;
  /** Tombol "Tambah room" di bawah daftar HP. */
  onAdd: () => void;
  /** HP: daftar terbuka sejak awal (story). */
  defaultOpen?: boolean;
  /**
   * `responsive` (bawaan): grid di md+, daftar lipat di HP lewat CSS.
   * `desktop` / `mobile`: hanya satu tata letak (dashboard memilih lewat media query).
   */
  layout?: "responsive" | "desktop" | "mobile";
  /**
   * Guru (S12): tautan "Room milikmu · Buka halaman room" untuk kartu `own`.
   * Disediakan route karena daftar ini tidak tahu router.
   */
  renderOwnLink?: (code: string) => ReactNode;
}

function Meta({ room }: { room: MonitorRoomCard }) {
  if (room.status === "closed") {
    return (
      <span className="flex flex-wrap items-center gap-1.5 text-xs text-text-muted">
        <span className="inline-flex items-center gap-1 rounded-sm bg-neutral-100 px-2 font-medium text-neutral-700">
          <Lock className="size-3" aria-hidden="true" />
          Ditutup
        </span>
        {closedRoomNote(room.closed_at)}
      </span>
    );
  }
  return <span className="text-xs text-text-muted">{room.entered_count} siswa sudah masuk</span>;
}

function RemoveButton({ code, onRemove }: { code: string; onRemove: (code: string) => void }) {
  return (
    <button
      type="button"
      aria-label={`Berhenti mengawasi ${code}`}
      onClick={() => onRemove(code)}
      className="flex size-11 shrink-0 items-center justify-center rounded-md text-text-muted hover:bg-surface-muted hover:text-text"
    >
      <X className="size-4" aria-hidden="true" />
    </button>
  );
}

/**
 * "Room yang diawasi" (FR-55, FR-56, FR-64): kartu seragam (grid min 300 px)
 * berisi Room ID, nama room satu baris + tooltip, "{n} siswa sudah masuk",
 * dan tombol ×; room ditutup bertanda Ditutup. Di HP daftar bisa dilipat.
 */
export function MonitorRoomList({
  rooms,
  onRemove,
  onAdd,
  defaultOpen = false,
  layout = "responsive",
  renderOwnLink,
}: MonitorRoomListProps) {
  const ownLink = (room: MonitorRoomCard) =>
    room.own && renderOwnLink ? renderOwnLink(room.code) : null;
  const [open, setOpen] = useState(defaultOpen);
  const panelId = useId();
  const summary = rooms
    .map((r) => (r.status === "closed" ? `${r.code} (ditutup)` : r.code))
    .join(" · ");

  const responsive = layout === "responsive";
  return (
    <>
      {layout !== "mobile" ? (
        <section
          aria-labelledby={`${panelId}-title`}
          className={cn("flex-col gap-2", responsive ? "hidden md:flex" : "flex")}
        >
          <h2 id={`${panelId}-title`} className="text-sm font-semibold text-text">
            Room yang diawasi
          </h2>
          <ul className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
            {rooms.map((room) => (
              <li
                key={room.code}
                className="relative flex min-h-12 items-center gap-3 rounded-md border border-border bg-surface py-1 pl-3"
              >
                <span className="font-mono text-sm font-semibold tracking-wide text-text">
                  {room.code}
                </span>
                <span className="flex min-w-0 flex-1 flex-col">
                  <TruncatedText
                    text={room.title ?? "Memuat…"}
                    className="text-sm font-semibold text-text"
                  />
                  <Meta room={room} />
                  {ownLink(room)}
                </span>
                <RemoveButton code={room.code} onRemove={onRemove} />
              </li>
            ))}
          </ul>
        </section>
      ) : null}

      {layout !== "desktop" ? (
        <section
          className={cn("rounded-lg border border-border bg-surface", responsive && "md:hidden")}
        >
          <button
            type="button"
            aria-expanded={open}
            aria-controls={panelId}
            onClick={() => setOpen((v) => !v)}
            className="flex min-h-12 w-full items-center gap-3 px-3 py-2 text-left"
          >
            <span className="flex min-w-0 flex-1 flex-col">
              <span className="text-sm font-semibold text-text">
                Room yang diawasi · {rooms.length}
              </span>
              <span className="truncate font-mono text-xs text-text-muted">{summary}</span>
            </span>
            {open ? (
              <ChevronUp className="size-5 shrink-0 text-text-muted" aria-hidden="true" />
            ) : (
              <ChevronDown className="size-5 shrink-0 text-text-muted" aria-hidden="true" />
            )}
          </button>
          {open ? (
            <div id={panelId} className="flex flex-col gap-2 border-t border-border p-3 pt-2">
              <ul className="flex flex-col gap-2">
                {rooms.map((room) => (
                  <li
                    key={room.code}
                    className="flex items-center gap-2 rounded-md border border-border py-2 pl-3"
                  >
                    <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                      <span className="font-mono text-xs font-semibold text-text-muted">
                        {room.code}
                      </span>
                      <span className="line-clamp-2 text-sm font-semibold text-text">
                        {room.title ?? "Memuat…"}
                      </span>
                      <Meta room={room} />
                      {ownLink(room)}
                    </span>
                    <RemoveButton code={room.code} onRemove={onRemove} />
                  </li>
                ))}
              </ul>
              <Button type="button" variant="secondary" className="w-full" onClick={onAdd}>
                <Plus aria-hidden="true" />
                Tambah room
              </Button>
            </div>
          ) : null}
        </section>
      ) : null}
    </>
  );
}
