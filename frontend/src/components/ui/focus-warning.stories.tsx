import type { Meta, StoryObj } from "@storybook/react-vite";

import { FocusWarning } from "./focus-warning";

const meta = {
  title: "UI/FocusWarning",
  component: FocusWarning,
  args: { open: true, onClose: () => undefined },
} satisfies Meta<typeof FocusWarning>;

export default meta;
type Story = StoryObj<typeof meta>;

export const PelanggaranPertama: Story = {};
export const SedangDilaporkanOffline: Story = { args: { reporting: true } };
export const Tertutup: Story = { args: { open: false } };
/** S15: batas room > 2, peringatan biasa dengan hitungan. */
export const DenganHitungan: Story = { args: { count: 2, limit: 5 } };
/** S15: satu pelanggaran lagi mengirim jawaban. */
export const PeringatanTerakhir: Story = { args: { count: 4, limit: 5 } };
