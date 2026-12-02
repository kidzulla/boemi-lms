import type { Meta, StoryObj } from "@storybook/react-vite";

import { CountdownTimer } from "./countdown-timer";

const meta = {
  title: "UI/CountdownTimer",
  component: CountdownTimer,
  args: { remainingMs: 42 * 60_000 + 15_000 },
} satisfies Meta<typeof CountdownTimer>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Normal: Story = {};
export const LebihDariSatuJam: Story = { args: { remainingMs: 95 * 60_000 } };
export const Warning: Story = { args: { remainingMs: 4 * 60_000 + 59_000 } };
export const KurangSatuMenit: Story = { args: { remainingMs: 42_000 } };
export const Habis: Story = { args: { remainingMs: 0 } };
