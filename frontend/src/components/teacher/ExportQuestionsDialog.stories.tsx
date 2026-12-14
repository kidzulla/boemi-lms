import type { Meta, StoryObj } from "@storybook/react-vite";

import { Button } from "@/components/ui/button";
import {
  EXPORT_BUTTON_LABEL,
  EXPORT_EMPTY_MESSAGE,
  EXPORT_FAILED_MESSAGE,
  EXPORT_IMAGE_FAILED_MESSAGE,
  ExportQuestionsDialog,
} from "./ExportQuestionsDialog";

const meta = {
  title: "Teacher/ExportQuestionsDialog",
  component: ExportQuestionsDialog,
  args: {
    open: true,
    onOpenChange: () => undefined,
    onExport: () => undefined,
  },
} satisfies Meta<typeof ExportQuestionsDialog>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Bawaan: PDF, 1 kolom, kunci jawaban ikut. */
export const Default: Story = {};
export const WordDipilih: Story = { args: { initialFormat: "docx" } };
export const DuaKolom: Story = { args: { initialColumns: 2 } };
export const TanpaKunci: Story = { args: { initialWithKey: false, missingKeyCount: 3 } };
/** Room Draf yang sebagian soalnya belum punya kunci (FR-111). */
export const AdaSoalTanpaKunci: Story = { args: { missingKeyCount: 3 } };
/** Aksara yang belum didukung huruf PDF: PDF nonaktif, Word terpilih (FR-113). */
export const PdfTidakTersedia: Story = { args: { pdfBlockedAt: "soal nomor 3, 7" } };
export const PdfTidakTersediaKarenaKop: Story = {
  args: { pdfBlockedAt: "soal nomor 3 dan judul atau kop" },
};
export const MenyiapkanFile: Story = { args: { busy: true } };
export const Gagal: Story = { args: { error: EXPORT_FAILED_MESSAGE } };
export const GambarGagalDimuat: Story = { args: { error: EXPORT_IMAGE_FAILED_MESSAGE } };

/** Room tanpa soal: tombol pembuka nonaktif dengan alasannya. */
export const TombolTanpaSoal: Story = {
  render: () => (
    <Button type="button" variant="secondary" disabled title={EXPORT_EMPTY_MESSAGE}>
      {EXPORT_BUTTON_LABEL}
    </Button>
  ),
};
