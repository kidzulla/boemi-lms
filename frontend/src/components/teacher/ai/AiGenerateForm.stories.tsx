import type { Meta, StoryObj } from "@storybook/react-vite";

import { AI_DAILY_LIMIT, AI_MONTHLY_LIMIT, AI_UNAVAILABLE } from "@/lib/teacher";

import { AiGenerateForm } from "./AiGenerateForm";
import { SUBJECTS, emptyFormValues, formValues } from "./fixtures";

const meta = {
  title: "Teacher/AI/AiGenerateForm",
  component: AiGenerateForm,
  args: {
    open: true,
    onOpenChange: () => undefined,
    onSubmit: () => undefined,
    initial: { ...formValues, topic: "" },
    subjects: SUBJECTS,
    remaining: 3,
    dailyLimit: 5,
    capacity: 88,
    questionLimit: 30,
    gradeHint: "Terisi dari kelas sasaran room",
    subjectHint: "Terisi dari mata pelajaran room",
  },
} satisfies Meta<typeof AiGenerateForm>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Frame 2A: kelas dan mapel terisi dari room. */
export const TerisiOtomatis: Story = {};
/** Frame 2B: tidak ada saran yang cocok persis. */
export const Kosong: Story = {
  args: {
    initial: emptyFormValues,
    gradeHint: "Kelas sasaran room berbeda tingkat. Pilih salah satu.",
    subjectHint: "Mapel room tidak ada di daftar kurikulum. Pilih yang paling sesuai.",
  },
};
/** Frame 2C: galat per field dari server. */
export const GalatValidasi: Story = {
  args: {
    initial: { ...emptyFormValues, topic: "abc" },
    serverErrors: {
      grade: "Pilih kelas.",
      subject: "Pilih mata pelajaran.",
      topic: "Isi bab atau subbab minimal 5 karakter.",
    },
  },
};
/** S20: sekolah mengizinkan gambar soal; pilihannya tampil dan belum dicentang. */
export const GambarDiizinkan: Story = { args: { figuresAvailable: true } };
/** S20: guru mencentang "Sertakan gambar bila perlu". */
export const GambarDicentang: Story = {
  args: { figuresAvailable: true, initial: { ...formValues, includeFigures: true } },
};
/** Frame 2D: sisa kapasitas 5 soal. */
export const RoomHampirPenuh: Story = {
  args: { capacity: 5, initial: { ...formValues, questionCount: 5 } },
};
/** Sekolah menaikkan batas soal sekali buat menjadi 50. */
export const BatasSekolahDinaikkan: Story = {
  args: { questionLimit: 50, initial: { ...formValues, questionCount: 50 } },
};
/** Sekolah menurunkan batas soal sekali buat menjadi 10. */
export const BatasSekolahDiturunkan: Story = {
  args: { questionLimit: 10, initial: { ...formValues, questionCount: 10 } },
};
/** Frame 5: diblokir cek relevansi, isian lama tetap, saran bisa dipakai. */
export const TidakRelevan: Story = {
  args: {
    initial: { ...formValues, topic: "Sistem pencernaan manusia" },
    notice: {
      variant: "danger",
      text: "Topik ini tidak sesuai dengan Matematika kelas 8. Topik ini materi IPA.",
      suggestions: ["SPLDV metode substitusi", "SPLDV metode eliminasi"],
    },
  },
};
/** Frame 7C: jatah habis saat kirim. */
export const JatahHabisSaatKirim: Story = {
  args: {
    initial: formValues,
    notice: { variant: "warning", text: `${AI_DAILY_LIMIT} Jatah pulih pukul 00.00.` },
  },
};
/** Frame 7D. */
export const BatasBulanan: Story = {
  args: { initial: formValues, notice: { variant: "warning", text: AI_MONTHLY_LIMIT } },
};
/** Frame 7E. */
export const FiturTidakTersedia: Story = {
  args: { initial: formValues, notice: { variant: "warning", text: AI_UNAVAILABLE } },
};
export const Mengirim: Story = { args: { initial: formValues, submitting: true } };
