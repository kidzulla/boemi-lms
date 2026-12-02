import type { Meta, StoryObj } from "@storybook/react-vite";

import { CopyField } from "./copy-field";

const meta = {
  title: "UI/CopyField",
  component: CopyField,
  args: { label: "Room ID", value: "AB7XY2", mono: true },
} satisfies Meta<typeof CopyField>;

export default meta;
type Story = StoryObj<typeof meta>;

export const RoomId: Story = {};
export const Link: Story = {
  args: {
    label: "Link room",
    value: "https://ujian.smpnusantara1.sch.id/r/AB7XY2",
    mono: false,
    hint: "Bagikan ke siswa lewat grup kelas.",
  },
};
/** Klik "Salin": tombol berubah menjadi "Tersalin" selama 2 detik. */
export const Copied: Story = {
  play: async ({ canvasElement }) => {
    const button = canvasElement.querySelector("button");
    button?.click();
  },
};
