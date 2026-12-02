import { useQuery } from "@tanstack/react-query";
import { Link, Navigate, createFileRoute } from "@tanstack/react-router";

import { ApiError, type ExamRoomInfo } from "@/api/client";
import { StudentShell } from "@/components/student/StudentShell";
import { Banner } from "@/components/ui/banner";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { usePageTitle } from "@/lib/branding/BrandingProvider";
import { roomErrorMessage, roomInfoQueryOptions } from "@/lib/student";

export const Route = createFileRoute("/_authed/siswa/ujian/$code/")({
  component: RoomInfoPage,
});

/** Aturan ujian di halaman info (desain InfoUjian; PRD 8.1–8.3, FR-30). */
/** Aturan ujian; batas pelanggaran mengikuti room (FR-70, ADR-19). */
function examRules(maxFocusViolations: number): string[] {
  return [
    "Kamu hanya punya 1x kesempatan mengerjakan ujian ini.",
    "Waktu mulai berjalan saat kamu menekan Mulai dan tidak bisa dijeda.",
    "Mode fokus aktif. Jangan pindah tab, pindah aplikasi, atau menutup browser.",
    `Jangan meninggalkan halaman ujian. Setelah ${maxFocusViolations} kali pelanggaran, jawabanmu langsung dikirim.`,
    "Jaga layar tetap menyala. Mematikan layar dihitung sebagai pelanggaran.",
    "Jawaban tersimpan otomatis. Jika koneksi putus, masuk lagi dan lanjutkan dengan sisa waktu.",
    "Nilai tampil setelah guru menutup ujian.",
  ];
}

function RoomInfoPage() {
  const { code } = Route.useParams();
  const { me } = Route.useRouteContext();
  const info = useQuery(roomInfoQueryOptions(code));
  usePageTitle(info.data ? info.data.title : "Ruang ujian");

  // Link room yang tidak bisa dibuka: kembali ke beranda, pesan di bawah
  // kolom Kode Ruang Ujian (desain KodeTidakTersedia / SudahMengerjakan).
  if (
    info.error instanceof ApiError &&
    (info.error.code === "ROOM_UNAVAILABLE" || info.error.code === "ALREADY_SUBMITTED")
  ) {
    return <Navigate to="/siswa" search={{ kode: code, galat: info.error.code }} replace />;
  }

  return (
    <StudentShell me={me} back={{ label: "Kembali" }} hideLogout width="narrow">
      {info.isPending ? (
        <p className="text-sm text-text-muted" aria-live="polite">
          Memeriksa ruang ujian…
        </p>
      ) : info.isError || !info.data ? (
        <EmptyState
          title={roomErrorMessage(info.error)}
          action={
            <Button asChild variant="secondary">
              <Link to="/siswa">Kembali ke beranda</Link>
            </Button>
          }
        />
      ) : (
        <RoomInfo room={info.data} code={code} />
      )}
    </StudentShell>
  );
}

function Stat({ label, value, unit }: { label: string; value: number; unit: string }) {
  return (
    <div className="flex flex-col gap-1 rounded-lg border border-border bg-surface p-4">
      <dt className="text-sm font-semibold text-text-muted">{label}</dt>
      <dd className="text-2xl font-bold tabular-nums text-text">
        {value} <small className="text-base font-medium text-text-muted">{unit}</small>
      </dd>
    </div>
  );
}

/**
 * Info ujian (FR-18–21; desain InfoUjian): mapel · guru, nama ujian, Room ID,
 * jumlah soal + durasi, Pembukaan dari guru (bila diisi), aturan ujian, Mulai.
 */
function RoomInfo({ room, code }: { room: ExamRoomInfo; code: string }) {
  return (
    <div className="flex flex-1 flex-col gap-6">
      <header className="flex flex-col gap-2">
        <p className="text-sm text-text-muted">
          {room.subject.name} · {room.teacher_name}
        </p>
        <h1 className="text-2xl font-bold text-text">{room.title}</h1>
        <p className="text-sm text-text-muted">
          Room ID{" "}
          <span className="font-mono font-semibold tracking-widest text-text">{room.code}</span>
        </p>
      </header>
      <dl className="grid grid-cols-2 gap-3">
        <Stat label="Jumlah soal" value={room.question_count} unit="soal" />
        <Stat label="Durasi" value={room.duration_minutes} unit="menit" />
      </dl>
      {room.opening_text ? (
        <section
          aria-labelledby="opening-heading"
          className="flex flex-col gap-2 rounded-lg border border-border bg-surface p-4 lg:p-6"
        >
          <h2 id="opening-heading" className="font-semibold text-text">
            Pembukaan dari guru
          </h2>
          <p className="whitespace-pre-wrap text-text">{room.opening_text}</p>
          <p className="text-sm text-text-muted">{room.teacher_name}</p>
        </section>
      ) : null}
      <section
        aria-labelledby="rules-heading"
        className="flex flex-col gap-3 rounded-lg border border-border bg-surface p-4 lg:p-6"
      >
        <h2 id="rules-heading" className="font-semibold text-text">
          Aturan ujian
        </h2>
        <ul className="flex list-disc flex-col gap-2 pl-5 text-text">
          {examRules(room.max_focus_violations).map((rule) => (
            <li key={rule}>{rule}</li>
          ))}
        </ul>
      </section>
      {room.attempt_in_progress ? (
        <Banner variant="warning" title="Kamu sudah mulai mengerjakan">
          Timer tetap berjalan. Lanjutkan untuk melihat jawaban yang sudah tersimpan.
        </Banner>
      ) : null}
      <div className="mt-auto flex lg:mt-0 lg:justify-end">
        <Button asChild size="lg" className="w-full lg:w-auto lg:min-w-40">
          <Link to="/siswa/ujian/$code/kerjakan" params={{ code }}>
            {room.attempt_in_progress ? "Lanjutkan" : "Mulai"}
          </Link>
        </Button>
      </div>
    </div>
  );
}
