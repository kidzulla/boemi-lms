import type { Meta, StoryObj } from "@storybook/react-vite";

import { ProgressTable } from "./ProgressTable";
import { progressRows } from "./report-fixtures";

const meta = {
  title: "Guru/ProgressTable",
  component: ProgressTable,
  args: { rows: progressRows, roomStatus: "active" },
} satisfies Meta<typeof ProgressTable>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Aktif: Story = {};
export const HitungMundur30Detik: Story = { args: { elapsedMs: 30_000 } };
export const Ditutup: Story = {
  args: {
    roomStatus: "closed",
    rows: progressRows.filter((r) => r.status !== "in_progress"),
  },
};
export const Memuat: Story = { args: { rows: [], loading: true } };
export const Kosong: Story = { args: { rows: [] } };
export const DenganWaktuPembaruan: Story = {
  args: { updatedAt: Date.UTC(2026, 10, 18, 1, 47), polling: true },
};
export const TanpaKelasSasaran: Story = { args: { hasTargets: false } };
/** S15: hitungan terhadap batas room, tombol Amnesti, dan baris yang baru diamnesti. */
export const DenganAmnesti: Story = {
  args: {
    maxFocusViolations: 4,
    onAmnesty: () => undefined,
    highlightedStudentId: "s5",
    rows: [
      { ...progressRows[1], violation_count: 3, active_violation_count: 3, can_amnesty: true },
      {
        ...progressRows[2],
        submit_reason: "focus_violation",
        violation_count: 4,
        active_violation_count: 4,
        can_amnesty: true,
      },
      {
        ...progressRows[1],
        student_id: "s5",
        full_name: "Eka Wulandari",
        attempt_id: "a5",
        violation_count: 4,
        active_violation_count: 0,
        amnesty_count: 1,
        page_closed_count: 0,
        can_amnesty: false,
      },
      progressRows[0],
    ],
  },
};
export const DenganAmnestiHP: Story = {
  args: DenganAmnesti.args,
  globals: { viewport: { value: "mobile1" } },
};
export const HP: Story = { globals: { viewport: { value: "mobile1" } } };
