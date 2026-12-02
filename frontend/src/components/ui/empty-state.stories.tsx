import type { Meta, StoryObj } from "@storybook/react-vite";

import { Button } from "./button";
import { EmptyState } from "./empty-state";

const meta = {
  title: "UI/EmptyState",
  component: EmptyState,
  args: {
    title: "Belum ada kelas",
    description: "Tambahkan kelas pertama lewat form di atas.",
  },
} satisfies Meta<typeof EmptyState>;

export default meta;
type Story = StoryObj<typeof meta>;

export const WithoutAction: Story = {};
export const WithAction: Story = {
  args: {
    title: "Belum ada mata pelajaran",
    description: "Guru pengampu butuh minimal satu mata pelajaran aktif.",
    action: <Button>Tambah mata pelajaran</Button>,
  },
};
