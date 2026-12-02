import { useQuery } from "@tanstack/react-query";
import { Link, Navigate, useNavigate } from "@tanstack/react-router";
import { Copy, Download, Info, RotateCcw, SquareX } from "lucide-react";
import { useEffect, useState } from "react";

import { ApiError, errorMessage, type ProgressRow, type RoomItem } from "@/api/client";
import { Banner } from "@/components/ui/banner";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { EmptyState } from "@/components/ui/empty-state";
import { StatCard } from "@/components/ui/stat-card";
import { StatusBadge } from "@/components/ui/status-badge";
import { useToast } from "@/components/ui/toast";
import { usePageTitle } from "@/lib/branding/BrandingProvider";
import {
  PROGRESS_REFRESH_MS,
  classNames,
  formatDateTime,
  outsideCaption,
  participantStats,
  progressQueryOptions,
  resultsQueryOptions,
  roomQueryOptions,
  useCloseRoom,
  useDeactivateRoom,
  useDownloadResults,
  useDuplicateRoom,
  useGrantAmnesty,
  useRaiseFocusLimit,
} from "@/lib/teacher";
import { formatCountdown } from "@/lib/monitor";
import { AmnestyDialog, RaiseFocusLimitDialog } from "./FocusDialogs";
import { PageHead } from "./PageHead";
import { ProgressTable } from "./ProgressTable";
import { HAS_ATTEMPTS_TITLE } from "./RoomActions";
import { CloseRoomDialog } from "./RoomDialogs";
import { RoomDetailCard, RoomShareCard } from "./RoomShareCard";
import { RoomTabs, type RoomTab } from "./RoomTabs";
import { OfValue, ResultsSummary } from "./ResultsSummary";
import { ResultsTable } from "./ResultsTable";

export const EXPORT_NOTE =
  "File Excel (.xlsx) berisi Nama, NISN, Kelas, Nilai, Jumlah Benar, Jumlah Soal, Waktu Mulai, Waktu Submit, Cara Submit, dan Jumlah Pelanggaran untuk semua peserta: siswa kelas sasaran (termasuk yang tidak mengerjakan) dan siswa lain yang ikut mengerjakan.";

/** Detik berjalan sejak `since`, supaya sisa waktu menghitung mundur di antara polling. */
function useElapsed(since: number, enabled: boolean): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!enabled) return;
    const t = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(t);
  }, [enabled]);
  return since > 0 ? Math.max(0, now - since) : 0;
}

export interface RoomPageProps {
  roomId: string;
  /** Tab dari URL; kosong = bawaan per status (Aktif → Progres, Ditutup → Nilai). */
  tab?: RoomTab;
}

/**
 * Halaman room Aktif (desain 07) dan rekap room Ditutup (desain 09) dalam satu
 * tata letak: kepala + aksi, bagikan + detail (Aktif) atau banner ditutup
 * (Ditutup), empat kartu angka, lalu tab Progres / Nilai. Room Draf dialihkan
 * ke Tulis Soal.
 */
export function RoomPage({ roomId, tab }: RoomPageProps) {
  const room = useQuery(roomQueryOptions(roomId));
  usePageTitle(room.data?.title ?? "Room");

  if (room.isPending) {
    return (
      <p className="text-sm text-text-muted" aria-live="polite">
        Memuat room…
      </p>
    );
  }
  if (room.isError || !room.data) {
    return (
      <Banner
        variant="warning"
        action={
          <Button asChild variant="secondary" size="sm">
            <Link to="/guru/room">Kembali ke daftar</Link>
          </Button>
        }
      >
        {errorMessage(room.error)}
      </Banner>
    );
  }
  if (room.data.status === "draft") {
    return <Navigate to="/guru/room/$id/soal" params={{ id: roomId }} search={{}} replace />;
  }
  return (
    <RoomView room={room.data} tab={tab ?? (room.data.status === "active" ? "progres" : "nilai")} />
  );
}

function RoomView({ room, tab }: { room: RoomItem; tab: RoomTab }) {
  const navigate = useNavigate();
  const { toast } = useToast();
  const active = room.status === "active";
  const hasTargets = room.target_classes.length > 0;

  const progress = useQuery({
    ...progressQueryOptions(room.id),
    refetchInterval: active ? PROGRESS_REFRESH_MS : false,
    enabled: active || tab === "progres",
  });
  const results = useQuery({
    ...resultsQueryOptions(room.id),
    enabled: !active || tab === "nilai",
  });
  const elapsed = useElapsed(progress.dataUpdatedAt, active && tab === "progres");

  const close = useCloseRoom();
  const deactivate = useDeactivateRoom();
  const duplicate = useDuplicateRoom();
  const exportFile = useDownloadResults();
  const [confirm, setConfirm] = useState<"close" | "deactivate" | "duplicate" | null>(null);
  const raiseLimit = useRaiseFocusLimit();
  const amnesty = useGrantAmnesty(room.id);
  const [raiseOpen, setRaiseOpen] = useState(false);
  const [amnestyRow, setAmnestyRow] = useState<ProgressRow | null>(null);
  /** Siswa yang baru diberi amnesti: barisnya disorot. */
  const [amnestied, setAmnestied] = useState<string | null>(null);
  const [downloaded, setDownloaded] = useState<string | null>(null);

  const progressStats = participantStats(progress.data?.items ?? [], hasTargets);
  const resultStats = participantStats(results.data?.items ?? [], hasTargets);
  const running =
    progress.data?.counts.in_progress ?? room.progress.started - room.progress.submitted;
  const notStarted = progress.data?.counts.not_started ?? 0;

  const runDuplicate = () =>
    duplicate.mutate(room.id, {
      onSuccess: (copy) => {
        setConfirm(null);
        toast({
          title: "Room disalin",
          description: `Draf baru dengan Room ID ${copy.code}.`,
          variant: "success",
        });
        void navigate({ to: "/guru/room/$id/soal", params: { id: copy.id }, search: {} });
      },
      onError: (err) => {
        setConfirm(null);
        toast({
          title: "Gagal menduplikat room",
          description: errorMessage(err),
          variant: "error",
        });
      },
    });

  const runClose = () =>
    close.mutate(room.id, {
      onSuccess: (res) => {
        setConfirm(null);
        toast({
          title: "Room ditutup",
          description:
            res.attempts_finalized > 0
              ? `${res.attempts_finalized} jawaban siswa dikirim otomatis. Nilai sudah tampil ke siswa.`
              : "Nilai sudah tampil ke siswa.",
          variant: "success",
        });
        void navigate({ to: "/guru/room/$id/nilai", params: { id: room.id } });
      },
      onError: (err) => {
        setConfirm(null);
        toast({ title: "Room gagal ditutup", description: errorMessage(err), variant: "error" });
      },
    });

  const runDeactivate = () =>
    deactivate.mutate(room.id, {
      onSuccess: () => {
        setConfirm(null);
        toast({ title: "Room kembali ke Draf", variant: "success" });
        void navigate({ to: "/guru/room/$id/soal", params: { id: room.id }, search: {} });
      },
      onError: (err) => {
        setConfirm(null);
        toast({
          title: "Room gagal dinonaktifkan",
          description: errorMessage(err),
          variant: "error",
        });
      },
    });

  const focusLimit = progress.data?.max_focus_violations ?? room.max_focus_violations;
  const runRaise = (limit: number) =>
    raiseLimit.mutate(
      { id: room.id, limit },
      {
        onSuccess: (updated) => {
          setRaiseOpen(false);
          toast({
            title: `Batas pelanggaran dinaikkan menjadi ${updated.max_focus_violations}`,
            variant: "success",
          });
        },
        onError: (err) => {
          setRaiseOpen(false);
          toast({
            title: "Batas gagal dinaikkan",
            description: errorMessage(err),
            variant: "error",
          });
        },
      },
    );
  // Sisa waktu siswa yang dipilih, dari jam server (`deadline_at` − `server_now`).
  const amnestyRemaining = (() => {
    const deadline = amnestyRow?.deadline_at;
    const serverNow = progress.data?.server_now;
    if (!deadline || !serverNow) return "–";
    const left = (Date.parse(deadline) - Date.parse(serverNow) - elapsed) / 1000;
    return formatCountdown(Math.max(0, Math.floor(left)));
  })();
  const runAmnesty = () => {
    const target = amnestyRow;
    if (!target?.attempt_id) return;
    amnesty.mutate(target.attempt_id, {
      onSuccess: () => {
        setAmnestyRow(null);
        setAmnestied(target.student_id);
        toast({ title: `Amnesti diberikan ke ${target.full_name}`, variant: "success" });
      },
      onError: (err) => {
        setAmnestyRow(null);
        toast({ title: "Amnesti gagal", description: errorMessage(err), variant: "error" });
      },
    });
  };

  const download = () => {
    setDownloaded(null);
    exportFile.mutate(room.id, {
      onSuccess: ({ fileName }) =>
        setDownloaded(`${fileName} · ${results.data?.items.length ?? 0} baris`),
      onError: (err) =>
        toast({ title: "Rekap gagal diunduh", description: errorMessage(err), variant: "error" }),
    });
  };

  const meta = [
    `${room.subject.name} · ${room.target_classes.length === 0 ? "tanpa kelas sasaran" : classNames(room.target_classes)}`,
    `${room.question_count} soal`,
    `${room.duration_minutes} menit`,
    active ? (
      `Diaktifkan ${formatDateTime(room.activated_at)}`
    ) : (
      <>
        Room ID <span className="font-mono text-text">{room.code}</span>
      </>
    ),
  ];

  const actions = active ? (
    <>
      {room.progress.started === 0 ? (
        <Button
          type="button"
          variant="ghost"
          onClick={() => setConfirm("deactivate")}
          title="Kembalikan ke Draf selama belum ada siswa yang mulai"
        >
          <RotateCcw aria-hidden="true" />
          Nonaktifkan
        </Button>
      ) : null}
      <Button type="button" variant="secondary" onClick={() => setConfirm("duplicate")}>
        <Copy aria-hidden="true" />
        Duplikat
      </Button>
      <Button type="button" variant="danger" onClick={() => setConfirm("close")}>
        <SquareX aria-hidden="true" />
        Tutup room
      </Button>
    </>
  ) : (
    <>
      <Button type="button" variant="secondary" onClick={() => setConfirm("duplicate")}>
        <Copy aria-hidden="true" />
        Duplikat untuk susulan
      </Button>
      <Button type="button" loading={exportFile.isPending} onClick={download}>
        {exportFile.isPending ? null : <Download aria-hidden="true" />}
        {exportFile.isPending ? "Menyiapkan rekap…" : "Unduh rekap"}
      </Button>
    </>
  );

  const panelId = "room-tab-panel";
  const resultsDraft = results.error instanceof ApiError && results.error.code === "ROOM_LOCKED";

  return (
    <>
      <PageHead
        title={room.title}
        crumbs={[{ label: "Daftar Room", to: "/guru/room" }, { label: room.title }]}
        badge={<StatusBadge kind={room.status} />}
        meta={meta}
        actions={actions}
      />

      {active ? (
        <div className="grid gap-4 lg:grid-cols-2">
          <RoomShareCard room={room} />
          <RoomDetailCard room={room} onRaiseFocusLimit={() => setRaiseOpen(true)} />
        </div>
      ) : (
        <>
          {downloaded ? (
            <Banner variant="success" title="Rekap diunduh">
              {downloaded}
            </Banner>
          ) : null}
          <Banner variant="info" title={`Room ditutup ${formatDateTime(room.closed_at)}`}>
            Nilai sudah tampil ke semua siswa di Riwayat Ujian. Room ini tidak bisa diaktifkan lagi.
          </Banner>
        </>
      )}

      {active ? (
        <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
          <StatCard
            label="Sudah mengirim"
            loading={progress.isPending}
            value={
              <OfValue
                value={progressStats.targetSubmitted}
                of={hasTargets ? progressStats.targetTotal : null}
              />
            }
            caption={outsideCaption(progressStats.outside)}
          />
          <StatCard
            label="Sedang mengerjakan"
            loading={progress.isPending}
            value={progressStats.inProgress}
          />
          <StatCard
            label="Belum mulai"
            loading={progress.isPending}
            value={progressStats.notStarted}
          />
          <StatCard
            label="Siswa dengan pelanggaran fokus"
            loading={progress.isPending}
            value={progressStats.withViolations}
          />
        </div>
      ) : (
        <ResultsSummary
          summary={results.data?.summary}
          loading={results.isPending}
          submitted={resultStats.targetSubmitted}
          participants={resultStats.targetTotal}
          caption={outsideCaption(resultStats.outside)}
        />
      )}

      <div className="flex flex-col gap-4">
        <RoomTabs roomId={room.id} current={tab} panelId={panelId} />
        <div
          id={panelId}
          role="tabpanel"
          aria-labelledby={`room-tab-${tab}`}
          className="flex flex-col gap-4"
        >
          {tab === "progres" ? (
            progress.isError ? (
              <Banner variant="warning">{errorMessage(progress.error)}</Banner>
            ) : (
              <ProgressTable
                rows={progress.data?.items ?? []}
                roomStatus={progress.data?.room_status ?? room.status}
                hasTargets={hasTargets}
                loading={progress.isPending}
                elapsedMs={elapsed}
                updatedAt={progress.dataUpdatedAt || undefined}
                polling={active}
                maxFocusViolations={focusLimit}
                onAmnesty={active ? setAmnestyRow : undefined}
                highlightedStudentId={amnestied}
              />
            )
          ) : resultsDraft ? (
            <EmptyState
              title="Rekap tersedia setelah room diaktifkan"
              description="Aktifkan room dan bagikan Room ID; nilai siswa muncul di sini begitu mereka mengirim jawaban."
            />
          ) : results.isError ? (
            <Banner variant="warning">{errorMessage(results.error)}</Banner>
          ) : (
            <>
              {active ? (
                <>
                  <Banner variant="warning" title="Nilai sementara, belum terlihat siswa">
                    Dihitung dari {results.data?.summary.submitted ?? 0} siswa yang sudah mengirim.
                    Siswa melihat nilai setelah room ditutup.
                  </Banner>
                  <ResultsSummary
                    variant="active"
                    summary={results.data?.summary}
                    loading={results.isPending}
                  />
                </>
              ) : null}
              <ResultsTable
                rows={results.data?.items ?? []}
                roomStatus={results.data?.room_status ?? room.status}
                questionCount={results.data?.question_count ?? room.question_count}
                hasTargets={hasTargets}
                loading={results.isPending}
                maxFocusViolations={results.data?.max_focus_violations ?? room.max_focus_violations}
              />
              {active ? null : (
                <p className="flex items-start gap-2 text-sm text-text-muted">
                  <Info className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
                  {EXPORT_NOTE}
                </p>
              )}
            </>
          )}
        </div>
      </div>

      <RaiseFocusLimitDialog
        open={raiseOpen}
        onOpenChange={setRaiseOpen}
        current={room.max_focus_violations}
        processing={raiseLimit.isPending}
        onConfirm={runRaise}
      />
      <AmnestyDialog
        open={amnestyRow !== null}
        onOpenChange={(o) => !o && setAmnestyRow(null)}
        row={amnestyRow}
        limit={focusLimit}
        roomCode={room.code}
        remaining={amnestyRemaining}
        processing={amnesty.isPending}
        onConfirm={runAmnesty}
      />
      <CloseRoomDialog
        open={confirm === "close"}
        onOpenChange={(o) => !o && setConfirm(null)}
        running={Math.max(0, running)}
        notStarted={notStarted}
        processing={close.isPending}
        onConfirm={runClose}
      />
      <ConfirmDialog
        open={confirm === "duplicate"}
        onOpenChange={(o) => !o && setConfirm(null)}
        title="Duplikat room?"
        description="Pengaturan, kelas sasaran, Pembukaan, dan semua soal disalin ke room Draf baru dengan Room ID baru. Room ini tidak berubah."
        confirmLabel="Duplikat"
        processing={duplicate.isPending}
        onConfirm={runDuplicate}
      />
      <ConfirmDialog
        open={confirm === "deactivate"}
        onOpenChange={(o) => !o && setConfirm(null)}
        title="Kembalikan ke Draf?"
        description={`Siswa tidak bisa masuk sampai room diaktifkan lagi. Soal tetap terkunci karena room pernah aktif; duplikat room bila ingin mengubah soal. ${room.progress.started > 0 ? HAS_ATTEMPTS_TITLE : ""}`}
        confirmLabel="Nonaktifkan"
        processing={deactivate.isPending}
        onConfirm={runDeactivate}
      />
    </>
  );
}
