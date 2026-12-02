import { useQuery } from "@tanstack/react-query";
import { Filter, Plus, X } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";

import type { MonitorParticipant, MonitorSnapshot } from "@/api/client";
import { Button } from "@/components/ui/button";
import { SearchField } from "@/components/ui/search-field";
import { useToast } from "@/components/ui/toast";
import { useMediaQuery } from "@/lib/hooks/use-media-query";
import {
  EMPTY_FILTERS,
  FILTER_COLUMNS,
  FILTER_COLUMN_LABEL,
  MONITOR_MAX_ROOMS,
  ROOM_GONE_MESSAGE,
  VIOLATION_KIND_LABEL,
  activeFilterCount,
  addRoomErrorMessage,
  applyFilters,
  chipLabel,
  fetchMonitorRoom,
  filterOptions,
  formatClock,
  liveStatusOf,
  newViolations,
  rowKey,
  snapshotQueryOptions,
  sortParticipants,
  titlesOf,
  useElapsed,
  useMonitorRooms,
  useMonitorStream,
  type FilterColumn,
  type FilterOption,
  type MonitorFilters,
} from "@/lib/monitor";
import { cn } from "@/lib/utils";
import { AddRoomDialog } from "./AddRoomDialog";
import { AlertSoundToggle } from "./AlertSoundToggle";
import { LiveStatusBadge } from "./LiveStatusBadge";
import { MonitorFilterSheet } from "./MonitorFilterSheet";
import { MonitorParticipantCard } from "./MonitorParticipantCard";
import { MonitorRoomList, type MonitorRoomCard } from "./MonitorRoomList";
import { EmptyBody, MonitorTable, type MonitorEmptyKind } from "./MonitorTable";
import { RemoveRoomDialog } from "./RemoveRoomDialog";

const MONITOR_ONLY_NOTE = "Hanya pemantauan. Nilai, NISN, dan jawaban siswa tidak ditampilkan.";

/** Tabel mulai lebar 768 px; di bawahnya kartu per siswa (DESIGN_SYSTEM 5.2). */
export const TABLE_QUERY = "(min-width: 768px)";

export interface AlertSound {
  enabled: boolean;
  toggle: () => void;
  play: () => void;
}

export interface MonitorDashboardProps {
  userId: string;
  /** "Pengawasan ujian" (pengawas) atau "Mode pengawas" (guru, S12). */
  heading: string;
  /** Teks di bawah judul (desktop) saat sudah ada room; bawaan teks pengawas. */
  description?: string;
  /** Dari `useAlertSound()` di shell, supaya tombol ikon HP bisa di bar atas. */
  sound: AlertSound;
  /** Bar atas HP sudah memuat tombol bunyi (`ProctorTopBar`). */
  soundInTopBar?: boolean;
  /** `/pengawas?room=KODE`: langsung menambah room ini. */
  initialCode?: string;
  /** Dipanggil setelah `initialCode` diproses (route menghapus `?room=`). */
  onInitialCodeHandled?: () => void;
  /** Guru (S12): Room ID milik guru ini, dari daftar room-nya. */
  ownCodes?: readonly string[];
  /** Guru (S12): tautan "Room milikmu · Buka halaman room" untuk room sendiri. */
  renderOwnRoomLink?: (code: string) => ReactNode;
}

/**
 * Dashboard pengawas (S11, docs/TRD.md 6.11, DESIGN_SYSTEM 5.2): daftar
 * "Room yang diawasi" di perangkat ini, pembaruan real-time lewat SSE (S13)
 * dengan cadangan snapshot semua room tiap 10 detik,
 * tabel (HP: kartu) dengan filter kolom dan cari nama, bunyi + toast untuk
 * pelanggaran baru dari siswa yang sedang tampil. Hanya-baca (FR-57).
 */
export function MonitorDashboard({
  userId,
  heading,
  description = MONITOR_ONLY_NOTE,
  sound,
  soundInTopBar = false,
  initialCode,
  onInitialCodeHandled,
  ownCodes,
  renderOwnRoomLink,
}: MonitorDashboardProps) {
  const desktop = useMediaQuery(TABLE_QUERY);
  const { toast } = useToast();
  const rooms = useMonitorRooms(userId);
  // S13: SSE mengisi cache snapshot; polling 10 detik hanya sebagai cadangan (FR-60).
  const mode = useMonitorStream(rooms.codes);
  const snapshotOptions = snapshotQueryOptions(rooms.codes);
  const snapshot = useQuery({
    ...snapshotOptions,
    enabled: rooms.codes.length > 0 && mode === "polling",
    refetchInterval: mode === "polling" ? snapshotOptions.refetchInterval : false,
  });
  const data: MonitorSnapshot | undefined = rooms.codes.length > 0 ? snapshot.data : undefined;
  const elapsedMs = useElapsed(data ? snapshot.dataUpdatedAt : undefined);

  const [filters, setFilters] = useState<MonitorFilters>(EMPTY_FILTERS);
  const [query, setQuery] = useState("");
  const [addOpen, setAddOpen] = useState(() => rooms.codes.length === 0 && !initialCode);
  const [addPending, setAddPending] = useState(false);
  const [addError, setAddError] = useState<string | undefined>();
  const [addDefault, setAddDefault] = useState("");
  const [removeCode, setRemoveCode] = useState<string | null>(null);
  const [sheetOpen, setSheetOpen] = useState(false);
  /** Judul dari `GET /monitor/rooms/{code}` sampai snapshot memuat room itu. */
  const [knownTitles, setKnownTitles] = useState<Record<string, string>>({});
  /** `MonitorRoomInfo.own` dari Tambah room (FR-63), digabung dengan `ownCodes`. */
  const [knownOwn, setKnownOwn] = useState<string[]>([]);
  const isOwn = (code: string) => knownOwn.includes(code) || (ownCodes?.includes(code) ?? false);

  const titles = useMemo(
    () => ({ ...knownTitles, ...titlesOf(data?.rooms ?? []) }),
    [knownTitles, data],
  );
  const ctx = useMemo(() => ({ titles }), [titles]);
  const items = useMemo(() => {
    const codes = new Set(rooms.codes);
    return (data?.items ?? []).filter((p) => codes.has(p.room_code));
  }, [data, rooms.codes]);
  const shown = useMemo(
    () => sortParticipants(applyFilters(items, filters, query, ctx)),
    [items, filters, query, ctx],
  );
  const options = useMemo(() => {
    const out = {} as Record<FilterColumn, FilterOption[]>;
    for (const c of FILTER_COLUMNS) out[c] = filterOptions(items, c, filters, query, ctx);
    return out;
  }, [items, filters, query, ctx]);

  const cards: MonitorRoomCard[] = rooms.codes.map((code) => ({
    ...(data?.rooms.find((r) => r.code === code) ?? {
      code,
      title: knownTitles[code] ?? null,
      status: "active",
      closed_at: null,
      entered_count: 0,
    }),
    own: isOwn(code),
  }));

  // Room yang tidak tersedia lagi (Draf, ditutup > 24 jam, hilang) dibuang dari daftar.
  const removeMany = rooms.removeMany;
  useEffect(() => {
    if (!data) return;
    const gone = data.rooms
      .filter((r) => r.status === "unavailable" && rooms.codes.includes(r.code))
      .map((r) => r.code);
    if (gone.length === 0) return;
    removeMany(gone);
    toast({ title: ROOM_GONE_MESSAGE, description: gone.join(", "), variant: "info" });
  }, [data, rooms.codes, removeMany, toast]);

  // Pelanggaran baru dari siswa yang lolos filter: bunyi + toast (FR-61).
  const previous = useRef<MonitorParticipant[] | undefined>(undefined);
  const shownRef = useRef(shown);
  useEffect(() => {
    shownRef.current = shown;
  }, [shown]);
  const play = sound.play;
  useEffect(() => {
    if (!data) return;
    const visible = new Set(shownRef.current.map(rowKey));
    const fresh = newViolations(previous.current, data.items, visible);
    previous.current = data.items;
    if (fresh.length === 0) return;
    play();
    for (const p of fresh.filter((f) => f.needs_attention)) {
      const kind = p.last_violation_kind ? VIOLATION_KIND_LABEL[p.last_violation_kind] : null;
      toast({
        title: p.last_chance
          ? `${p.full_name}: kesempatan terakhir`
          : `${p.full_name} perlu ditegur`,
        description: [p.class_name, p.room_code, kind, formatClock(p.last_violation_at)]
          .filter(Boolean)
          .join(" · "),
        variant: "warning",
      });
    }
  }, [data, play, toast]);

  const openAdd = useCallback((code = "") => {
    setAddDefault(code);
    setAddError(undefined);
    setAddOpen(true);
  }, []);

  const add = rooms.add;
  const codes = rooms.codes;
  const submitAdd = useCallback(
    async (code: string) => {
      if (codes.includes(code)) {
        setAddOpen(false);
        return;
      }
      if (codes.length >= MONITOR_MAX_ROOMS) {
        setAddDefault(code);
        setAddError(`Maksimal ${MONITOR_MAX_ROOMS} room yang diawasi`);
        setAddOpen(true);
        return;
      }
      setAddPending(true);
      setAddError(undefined);
      try {
        const info = await fetchMonitorRoom(code);
        setKnownTitles((t) => ({ ...t, [info.code]: info.title }));
        if (info.own) setKnownOwn((o) => (o.includes(info.code) ? o : [...o, info.code]));
        add(info.code);
        setAddOpen(false);
      } catch (error) {
        setAddDefault(code);
        setAddError(addRoomErrorMessage(error));
        setAddOpen(true);
      } finally {
        setAddPending(false);
      }
    },
    [codes, add],
  );

  // `/pengawas?room=KODE`: tambahkan langsung sekali saat halaman dibuka.
  const handledInitial = useRef(false);
  useEffect(() => {
    if (!initialCode || handledInitial.current) return;
    handledInitial.current = true;
    void submitAdd(initialCode).finally(() => onInitialCodeHandled?.());
  }, [initialCode, submitAdd, onInitialCodeHandled]);

  const setColumn = (column: FilterColumn, values: string[]) =>
    setFilters((f) => ({ ...f, [column]: values }));
  const clearFilters = () => setFilters(EMPTY_FILTERS);
  const columnsFiltered = FILTER_COLUMNS.filter((c) => filters[c].length > 0).length;
  const hasRooms = codes.length > 0;
  const emptyKind: MonitorEmptyKind = !hasRooms
    ? "no-rooms"
    : !data && snapshot.isPending
      ? "loading"
      : "no-match";
  const removeTarget = removeCode ? { code: removeCode, title: titles[removeCode] ?? null } : null;
  const countText = `${shown.length} dari ${items.length} siswa`;
  const serverNow = data?.server_now ?? new Date().toISOString();

  const chips =
    activeFilterCount(filters) > 0 ? (
      <div className={cn("flex gap-2", desktop ? "flex-wrap" : "overflow-x-auto pb-1")}>
        {FILTER_COLUMNS.filter((c) => filters[c].length > 0).map((c) => (
          <span
            key={c}
            className="inline-flex h-8 shrink-0 items-center gap-1 rounded-md bg-primary-50 pl-3 text-sm font-medium text-primary-700"
          >
            {FILTER_COLUMN_LABEL[c]}:{" "}
            {filters[c].map((v) => chipLabel(c, v).split(": ")[1]).join(", ")}
            <button
              type="button"
              aria-label={`Hapus filter ${FILTER_COLUMN_LABEL[c]}`}
              onClick={() => setColumn(c, [])}
              className="flex size-8 items-center justify-center rounded-md hover:bg-surface-muted"
            >
              <X className="size-3.5" aria-hidden="true" />
            </button>
          </span>
        ))}
        {desktop ? (
          <button
            type="button"
            onClick={clearFilters}
            className="h-8 shrink-0 px-2 text-sm font-medium text-primary-700 hover:underline"
          >
            Hapus semua filter
          </button>
        ) : null}
      </div>
    ) : null;

  return (
    <div className="flex flex-col gap-4">
      <div
        className={cn("flex gap-3", desktop ? "flex-row items-end justify-between" : "flex-col")}
      >
        <div className="flex flex-col gap-2">
          <div className="flex flex-wrap items-center gap-3">
            <h1 className={cn("font-semibold text-text", desktop ? "text-2xl" : "text-xl")}>
              {heading}
            </h1>
            {hasRooms ? <LiveStatusBadge status={liveStatusOf(mode, snapshot.isError)} /> : null}
          </div>
          {desktop ? (
            <p className="text-sm text-text-muted">
              {hasRooms
                ? description
                : "Tambahkan Room ID ujian yang kamu awasi. Semua siswanya tampil di satu tabel."}
            </p>
          ) : null}
        </div>
        {desktop ? (
          <div className="flex shrink-0 gap-2">
            {hasRooms ? <AlertSoundToggle on={sound.enabled} onToggle={sound.toggle} /> : null}
            <Button type="button" aria-haspopup="dialog" onClick={() => openAdd()}>
              <Plus aria-hidden="true" />
              Tambah room
            </Button>
          </div>
        ) : hasRooms && !soundInTopBar ? (
          <AlertSoundToggle on={sound.enabled} onToggle={sound.toggle} />
        ) : null}
      </div>

      {hasRooms ? (
        <MonitorRoomList
          rooms={cards}
          onRemove={setRemoveCode}
          onAdd={() => openAdd()}
          layout={desktop ? "desktop" : "mobile"}
          renderOwnLink={renderOwnRoomLink}
        />
      ) : null}

      {desktop ? (
        <>
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex flex-wrap items-center gap-2">
              <SearchField
                label="Cari nama siswa"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                className="w-56"
              />
              {chips}
            </div>
            {hasRooms ? <p className="text-sm text-text-muted">{countText}</p> : null}
          </div>
          <MonitorTable
            rows={shown}
            titles={titles}
            serverNow={serverNow}
            elapsedMs={elapsedMs}
            filterOptions={options}
            filters={filters}
            onFilterChange={setColumn}
            emptyKind={emptyKind}
            onAdd={() => openAdd()}
          />
        </>
      ) : hasRooms ? (
        <>
          <div className="sticky top-16 z-10 -mx-4 flex flex-col gap-2 bg-surface-muted px-4 pb-2 pt-3">
            <div className="flex gap-2">
              <SearchField
                label="Cari nama siswa"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                className="min-w-0 flex-1"
              />
              <button
                type="button"
                aria-haspopup="dialog"
                onClick={() => setSheetOpen(true)}
                className={cn(
                  "inline-flex h-10 shrink-0 items-center gap-1.5 rounded-md border px-3 text-sm font-medium",
                  columnsFiltered > 0
                    ? "border-primary-600 bg-primary-50 text-primary-700"
                    : "border-border bg-surface text-text",
                )}
              >
                <Filter className="size-4" aria-hidden="true" />
                Filter
                {columnsFiltered > 0 ? (
                  <span className="flex size-5 items-center justify-center rounded-full bg-primary-600 text-xs font-semibold text-neutral-0">
                    {columnsFiltered}
                  </span>
                ) : null}
              </button>
            </div>
            {chips}
            <p className="text-sm text-text-muted">{countText}</p>
          </div>
          {shown.length === 0 ? (
            <div className="rounded-lg border border-border bg-surface px-4 py-10">
              <EmptyBody kind={emptyKind} />
            </div>
          ) : (
            <ul aria-label="Siswa yang diawasi" className="flex flex-col gap-2 pb-6">
              {shown.map((p) => (
                <li key={rowKey(p)}>
                  <MonitorParticipantCard
                    participant={p}
                    title={titles[p.room_code] ?? p.room_code}
                    serverNow={serverNow}
                    elapsedMs={elapsedMs}
                  />
                </li>
              ))}
            </ul>
          )}
        </>
      ) : (
        <div className="flex flex-col items-center gap-2 rounded-lg border border-border bg-surface p-6 text-center">
          <p className="text-base font-medium text-text">Belum ada room yang diawasi</p>
          <p className="text-sm text-text-muted">
            Tambahkan Room ID ujian yang kamu awasi. Kamu bisa menambah beberapa room, semua
            siswanya tampil di satu daftar.
          </p>
          <Button type="button" className="mt-2 h-12 w-full" onClick={() => openAdd()}>
            <Plus aria-hidden="true" />
            Tambah room
          </Button>
        </div>
      )}

      <AddRoomDialog
        open={addOpen}
        onOpenChange={setAddOpen}
        onSubmit={(code) => void submitAdd(code)}
        pending={addPending}
        error={addError}
        onEdit={() => setAddError(undefined)}
        defaultCode={addDefault}
        placement={desktop ? "center" : "bottom"}
      />
      <RemoveRoomDialog
        room={removeTarget}
        onOpenChange={(open) => (open ? undefined : setRemoveCode(null))}
        onConfirm={(code) => {
          rooms.remove(code);
          setFilters((f) => ({ ...f, room: f.room.filter((c) => c !== code) }));
          setRemoveCode(null);
        }}
      />
      {desktop ? null : (
        <MonitorFilterSheet
          open={sheetOpen}
          onOpenChange={setSheetOpen}
          options={options}
          filters={filters}
          onFilterChange={setColumn}
          onClear={clearFilters}
          shownCount={shown.length}
          titles={titles}
        />
      )}
    </div>
  );
}
