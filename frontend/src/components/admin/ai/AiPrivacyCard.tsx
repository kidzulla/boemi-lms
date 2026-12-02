import { Check, X } from "lucide-react";

const SENT = [
  "Kelas (7, 8, atau 9)",
  "Mata pelajaran",
  "Bab atau subbab yang diketik guru",
  "Tingkat kesulitan, jumlah opsi, jumlah soal",
];

const NEVER_SENT = [
  "Nama dan data siswa, guru, sekolah",
  "NISN, nilai, dan jawaban siswa",
  "Soal lain di room dan gambar",
  "Identitas instalasi",
];

/**
 * Kartu "Yang dikirim ke penyedia AI" (PRD AI 7, docs/DESIGN_SYSTEM.md 5.4):
 * supaya super admin tahu apa yang ia setujui. Ikon selalu didampingi teks.
 */
export function AiPrivacyCard() {
  return (
    <section
      aria-labelledby="ai-privacy-title"
      className="flex flex-col gap-4 rounded-lg bg-surface p-4 shadow-card"
    >
      <h2 id="ai-privacy-title" className="text-lg font-semibold text-text">
        Yang dikirim ke penyedia AI
      </h2>
      <div className="flex flex-col gap-2">
        <h3 className="text-sm font-medium text-text">Dikirim saat guru membuat soal</h3>
        <ul className="flex flex-col gap-1 text-sm text-text">
          {SENT.map((item) => (
            <li key={item} className="flex items-start gap-2">
              <Check className="mt-0.5 size-4 shrink-0 text-success-600" aria-hidden="true" />
              {item}
            </li>
          ))}
        </ul>
      </div>
      <div className="flex flex-col gap-2 border-t border-border pt-4">
        <h3 className="text-sm font-medium text-text">Tidak pernah dikirim</h3>
        <ul className="flex flex-col gap-1 text-sm text-text">
          {NEVER_SENT.map((item) => (
            <li key={item} className="flex items-start gap-2">
              <X className="mt-0.5 size-4 shrink-0 text-danger-600" aria-hidden="true" />
              {item}
            </li>
          ))}
        </ul>
      </div>
      <p className="border-t border-border pt-4 text-sm text-text-muted">
        API key disimpan terenkripsi di server sekolah ini dan tidak pernah dikirim ke browser
        maupun ke Boemi LMS.
      </p>
    </section>
  );
}
