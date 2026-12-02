import type { Meta, StoryObj } from "@storybook/react-vite";

import { LiveStatusBadge } from "./LiveStatusBadge";

const meta = {
  title: "Monitor/LiveStatusBadge",
  component: LiveStatusBadge,
  args: { status: "polling" },
} satisfies Meta<typeof LiveStatusBadge>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Cadangan: SSE gagal 3 kali (atau server penuh, 429), snapshot tiap 10 detik. */
export const DiperbaruiTiap10Detik: Story = {};
/** Stream sedang dibuka / disambung ulang, atau polling cadangan gagal. */
export const MenyambungUlang: Story = { args: { status: "reconnecting" } };
/** S13: stream SSE tersambung, perubahan tampil ≤ 2 detik (FR-59). */
export const Langsung: Story = { args: { status: "live" } };
