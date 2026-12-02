import type { Meta, StoryObj } from "@storybook/react-vite";

import { resultRows } from "./report-fixtures";
import { ResultsTable } from "./ResultsTable";

const meta = {
  title: "Guru/ResultsTable",
  component: ResultsTable,
  args: { rows: resultRows, roomStatus: "closed", questionCount: 10 },
} satisfies Meta<typeof ResultsTable>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Ditutup: Story = {};
export const AktifPemantauan: Story = { args: { roomStatus: "active" } };
export const Memuat: Story = { args: { rows: [], loading: true } };
export const Kosong: Story = { args: { rows: [] } };
export const TanpaKelasSasaran: Story = { args: { hasTargets: false } };
export const HP: Story = { globals: { viewport: { value: "mobile1" } } };
