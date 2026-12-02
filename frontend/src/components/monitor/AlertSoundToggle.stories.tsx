import type { Meta, StoryObj } from "@storybook/react-vite";

import { AlertSoundToggle } from "./AlertSoundToggle";

const meta = {
  title: "Monitor/AlertSoundToggle",
  component: AlertSoundToggle,
  args: { on: true, onToggle: () => undefined },
} satisfies Meta<typeof AlertSoundToggle>;

export default meta;
type Story = StoryObj<typeof meta>;

export const BunyiMenyala: Story = {};
export const BunyiMati: Story = { args: { on: false } };
/** Tombol ikon di bar atas HP. */
export const IkonMenyala: Story = { args: { variant: "icon" } };
export const IkonMati: Story = { args: { variant: "icon", on: false } };
