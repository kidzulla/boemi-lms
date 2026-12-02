import type { Meta, StoryObj } from "@storybook/react-vite";

import { StatCard } from "./stat-card";

const meta = {
  title: "UI/StatCard",
  component: StatCard,
  args: { label: "Guru aktif", value: 24, caption: "2 akun nonaktif" },
} satisfies Meta<typeof StatCard>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Number: Story = {};
export const Loading: Story = { args: { loading: true } };
