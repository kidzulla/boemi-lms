import type { Meta, StoryObj } from "@storybook/react-vite";

import { SaveIndicator } from "./save-indicator";

const meta = {
  title: "UI/SaveIndicator",
  component: SaveIndicator,
  args: { status: "saved", onRetry: () => undefined },
} satisfies Meta<typeof SaveIndicator>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Menyimpan: Story = { args: { status: "saving" } };
export const Tersimpan: Story = {};
export const GagalCobaLagi: Story = { args: { status: "failed" } };
export const Idle: Story = { args: { status: "idle" } };
