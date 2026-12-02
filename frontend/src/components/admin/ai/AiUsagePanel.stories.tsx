import type { Meta, StoryObj } from "@storybook/react-vite";

import { AiUsagePanel } from "./AiUsagePanel";
import { emptyUsage, filledUsage, noPriceUsage } from "./fixtures";

const meta = {
  title: "Admin/AI/AiUsagePanel",
  component: AiUsagePanel,
  args: { period: "30d", onPeriodChange: () => undefined, usage: filledUsage },
} satisfies Meta<typeof AiUsagePanel>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Artboard J: total, tabel per guru, "–" bila tidak ada informasi harga. */
export const Terisi: Story = {};
/** Model di luar tabel harga: hanya jumlah token, tanpa kartu dan kolom biaya. */
export const TanpaInformasiHarga: Story = { args: { usage: noPriceUsage } };
/** Artboard I: belum ada pemakaian pada periode ini. */
export const Kosong: Story = { args: { usage: emptyUsage } };
export const Memuat: Story = { args: { usage: undefined, loading: true } };
export const GagalDimuat: Story = { args: { usage: undefined, failed: true } };
/** K9: pemakaian bulan ini mencapai 80% batas token sekolah. */
export const MendekatiBatasBulanan: Story = {
  args: { usage: { ...filledUsage, monthly_level: "warning", monthly_percent: 83 } },
};
/** K9: batas token bulanan tercapai, permintaan baru ditolak. */
export const BatasBulananTercapai: Story = {
  args: { usage: { ...filledUsage, monthly_level: "reached", monthly_percent: 104 } },
};
export const HariIni: Story = {
  args: { period: "today", usage: { ...filledUsage, period: "today", from: "2026-11-28" } },
};
