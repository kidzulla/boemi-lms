import { Banner } from "@/components/ui/banner";
import { cn } from "@/lib/utils";

const STEPS: { title: string; text: string }[] = [
  { title: "Detail room", text: "Room tersimpan sebagai Draf dan mendapat Room ID." },
  { title: "Tulis soal", text: "Pilihan ganda, 2–5 opsi, satu kunci jawaban." },
  { title: "Pratinjau", text: "Lihat halaman pembukaan dan soal seperti tampilan siswa." },
  { title: "Aktifkan dan bagikan", text: "Salin Room ID atau link ke siswa." },
];

export interface CreateRoomStepsProps {
  /** Langkah yang sedang dikerjakan, 1–4. */
  current: 1 | 2 | 3 | 4;
}

/** Kolom kanan Buat Room (desain 03): empat langkah membuat ujian + catatan satu kali kesempatan. */
export function CreateRoomSteps({ current }: CreateRoomStepsProps) {
  return (
    <aside className="flex flex-col gap-4">
      <section
        aria-labelledby="steps-title"
        className="flex flex-col gap-4 rounded-lg border border-border bg-surface p-4 shadow-card"
      >
        <h2 id="steps-title" className="text-base font-semibold text-text">
          Langkah membuat ujian
        </h2>
        <ol className="flex flex-col gap-4">
          {STEPS.map((s, i) => {
            const n = i + 1;
            const now = n === current;
            return (
              <li key={s.title} className="flex gap-3" aria-current={now ? "step" : undefined}>
                <span
                  aria-hidden="true"
                  className={cn(
                    "flex size-7 shrink-0 items-center justify-center rounded-full text-sm font-semibold",
                    now ? "bg-primary-600 text-neutral-0" : "bg-neutral-100 text-text-muted",
                  )}
                >
                  {n}
                </span>
                <span className="flex flex-col gap-0.5 text-sm text-text-muted">
                  <b className="font-semibold text-text">{s.title}</b>
                  {s.text}
                </span>
              </li>
            );
          })}
        </ol>
      </section>
      <Banner variant="info" title="Satu kali kesempatan">
        Siswa hanya bisa mengerjakan room ini sekali, dengan mode fokus aktif.
      </Banner>
    </aside>
  );
}
