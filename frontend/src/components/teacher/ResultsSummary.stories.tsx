import type { Meta, StoryObj } from "@storybook/react-vite";

import { resultsSummary } from "./report-fixtures";
import { ResultsSummary } from "./ResultsSummary";

const meta = {
  title: "Guru/ResultsSummary",
  component: ResultsSummary,
  args: { summary: resultsSummary },
} satisfies Meta<typeof ResultsSummary>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Terisi: Story = {};
export const BelumAdaNilai: Story = {
  args: {
    summary: {
      participants: 32,
      submitted: 0,
      average_score: null,
      highest_score: null,
      lowest_score: null,
    },
  },
};
export const Memuat: Story = { args: { summary: undefined, loading: true } };
export const DenganSiswaLuarKelas: Story = {
  args: { submitted: 31, participants: 32, caption: "+1 siswa di luar kelas sasaran" },
};
export const SementaraRoomAktif: Story = { args: { variant: "active" } };
