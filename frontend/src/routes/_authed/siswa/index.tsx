import { useQuery, useQueryClient } from "@tanstack/react-query";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { useState } from "react";

import { type HistoryStatus, errorMessage } from "@/api/client";
import { HistoryEmpty } from "@/components/student/HistoryEmpty";
import { HistoryList } from "@/components/student/HistoryList";
import { RoomCodeForm } from "@/components/student/RoomCodeForm";
import { StudentShell } from "@/components/student/StudentShell";
import { Banner } from "@/components/ui/banner";
import { Button } from "@/components/ui/button";
import { FilterChips } from "@/components/ui/filter-chips";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/lite-dialog";
import { usePageTitle } from "@/lib/branding/BrandingProvider";
import { DESKTOP_QUERY, useMediaQuery } from "@/lib/hooks/use-media-query";
import {
  HISTORY_FILTER_OPTIONS,
  type HistoryFilter,
  historyQueryOptions,
  isHistoryFilter,
  roomErrorMessage,
  roomInfoQueryOptions,
} from "@/lib/student";
import { isRoomCodeShape, normalizeRoomCode } from "@/lib/student/room-code";

/** Link room yang tidak bisa dibuka kembali ke beranda dengan pesannya (desain KodeTidakTersedia). */
export type RoomEntryError = "ROOM_UNAVAILABLE" | "ALREADY_SUBMITTED";

interface StudentHomeSearch {
  status?: HistoryStatus;
  /** Kode dari link room yang ditolak; mengisi kolom Kode Ruang Ujian. */
  kode?: string;
  galat?: RoomEntryError;
}

const ENTRY_ERROR_MESSAGE: Record<RoomEntryError, string> = {
  ROOM_UNAVAILABLE: "Room tidak tersedia",
  ALREADY_SUBMITTED: "Kamu sudah mengerjakan ujian ini",
};

export const Route = createFileRoute("/_authed/siswa/")({
  validateSearch: (search: Record<string, unknown>): StudentHomeSearch => {
    const kode = typeof search.kode === "string" ? normalizeRoomCode(search.kode) : "";
    const galat = search.galat;
    return {
      status: isHistoryFilter(search.status) && search.status !== "all" ? search.status : undefined,
      kode: isRoomCodeShape(kode) ? kode : undefined,
      galat: galat === "ROOM_UNAVAILABLE" || galat === "ALREADY_SUBMITTED" ? galat : undefined,
    };
  },
  component: StudentHome,
});

/**
 * Beranda siswa (FR-16, FR-31; desain Beranda / BerandaKosong / MasukRoom):
 * HP = kartu "Ada ujian dari gurumu?" yang membuka bottom sheet Kode Ruang
 * Ujian; desktop = kolom kode di kiri, Riwayat Ujian (tabel) di kanan.
 * Kode diperiksa dulu ke server; Room tidak tersedia / sudah mengerjakan
 * tampil di bawah kolom, bukan di halaman lain.
 */
function StudentHome() {
  const { me } = Route.useRouteContext();
  const { status, kode, galat } = Route.useSearch();
  const filter: HistoryFilter = status ?? "all";
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const desktop = useMediaQuery(DESKTOP_QUERY);
  const history = useQuery(historyQueryOptions(status));
  const [sheetOpen, setSheetOpen] = useState(Boolean(kode && galat));
  const [checking, setChecking] = useState(false);
  const [codeError, setCodeError] = useState<string | undefined>(
    kode && galat ? ENTRY_ERROR_MESSAGE[galat] : undefined,
  );
  usePageTitle("Beranda");

  const enterRoom = async (code: string) => {
    setChecking(true);
    setCodeError(undefined);
    try {
      await queryClient.fetchQuery(roomInfoQueryOptions(code));
      void navigate({ to: "/siswa/ujian/$code", params: { code } });
    } catch (error) {
      setCodeError(roomErrorMessage(error));
      setChecking(false);
    }
  };

  const codeForm = (variant: "inline" | "sheet") => (
    <RoomCodeForm
      variant={variant}
      defaultCode={kode}
      pending={checking}
      error={codeError}
      onEdit={() => setCodeError(undefined)}
      onSubmit={(code) => void enterRoom(code)}
      autoFocus={variant === "sheet"}
    />
  );

  const firstName = me.full_name.trim().split(/\s+/)[0] ?? me.full_name;
  const historyEmpty = filter === "all" && history.isSuccess && history.data.items.length === 0;

  return (
    <StudentShell me={me}>
      <div className="flex flex-col gap-6 lg:flex-row lg:items-start lg:gap-8">
        <div className="flex flex-col gap-6 lg:w-full lg:max-w-xs">
          <header className="flex flex-col gap-1">
            <h1 className="text-xl font-bold text-text">Halo, {firstName}</h1>
            <p className="text-sm text-text-muted">
              {desktop ? "Masukkan Room ID dari gurumu untuk mulai ujian." : me.full_name}
            </p>
          </header>
          {desktop ? (
            codeForm("inline")
          ) : (
            <section
              aria-labelledby="enter-room-heading"
              className="flex flex-col gap-3 rounded-lg border border-border bg-surface p-4"
            >
              <div className="flex flex-col gap-0.5">
                <h2 id="enter-room-heading" className="font-semibold text-text">
                  Ada ujian dari gurumu?
                </h2>
                <p className="text-sm text-text-muted">
                  Siapkan Room ID, lalu masuk ke ruang ujian.
                </p>
              </div>
              <Button type="button" size="lg" className="w-full" onClick={() => setSheetOpen(true)}>
                Masuk ruang ujian
              </Button>
            </section>
          )}
        </div>

        <section
          aria-labelledby="history-heading"
          className="flex min-w-0 flex-col gap-3 lg:flex-1 lg:gap-4"
        >
          <h2 id="history-heading" className="font-semibold text-text lg:text-xl lg:font-bold">
            Riwayat Ujian
          </h2>
          {history.isError ? (
            <Banner variant="warning" title="Riwayat belum bisa dimuat">
              {errorMessage(history.error)}
            </Banner>
          ) : historyEmpty ? (
            <HistoryEmpty />
          ) : (
            <>
              <FilterChips<HistoryFilter>
                label="Filter status riwayat"
                variant="pill"
                className="-mx-4 flex-nowrap overflow-x-auto px-4 lg:mx-0 lg:flex-wrap lg:px-0"
                value={filter}
                onChange={(value) =>
                  void navigate({
                    to: "/siswa",
                    search: value === "all" ? {} : { status: value },
                    replace: true,
                  })
                }
                options={HISTORY_FILTER_OPTIONS}
              />
              <HistoryList items={history.data?.items ?? []} loading={history.isPending} />
            </>
          )}
        </section>
      </div>

      {desktop ? null : (
        <Dialog
          open={sheetOpen}
          onOpenChange={(open) => (checking ? undefined : setSheetOpen(open))}
        >
          <DialogContent placement="bottom" hideClose className="pb-6 pt-4">
            <div className="flex items-start justify-between gap-3">
              <DialogTitle className="pt-2 text-xl font-bold">Masuk ruang ujian</DialogTitle>
              <Button
                type="button"
                variant="ghost"
                className="px-3 text-primary-700"
                onClick={() => setSheetOpen(false)}
              >
                Tutup
              </Button>
            </div>
            {codeForm("sheet")}
          </DialogContent>
        </Dialog>
      )}
    </StudentShell>
  );
}
