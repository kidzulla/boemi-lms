import type { Meta, StoryObj } from "@storybook/react-vite";

import { ConnectionBanner } from "./connection-banner";

const meta = {
  title: "UI/ConnectionBanner",
  component: ConnectionBanner,
  args: { visible: true },
} satisfies Meta<typeof ConnectionBanner>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Offline: Story = {};
export const GagalSimpanDenganCobaLagi: Story = { args: { onRetry: () => undefined } };
export const Tersambung: Story = { args: { visible: false } };
