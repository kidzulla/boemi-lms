import type { Meta, StoryObj } from "@storybook/react-vite";

import { AiStatusCard } from "./AiStatusCard";
import {
  activeConfig,
  inactiveConfig,
  notConfigured,
  problemConfig,
  unreadableKeyConfig,
} from "./fixtures";

const meta = {
  title: "Admin/AI/AiStatusCard",
  component: AiStatusCard,
  args: { config: notConfigured, onEnable: () => undefined, onDisable: () => undefined },
} satisfies Meta<typeof AiStatusCard>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Artboard A: belum ada konfigurasi, tanpa tombol. */
export const BelumDikonfigurasi: Story = {};
/** Artboard D: Aktif dengan tombol Nonaktifkan. */
export const Aktif: Story = { args: { config: activeConfig } };
/** Artboard F: Nonaktif dengan tombol Aktifkan lagi. */
export const Nonaktif: Story = { args: { config: inactiveConfig } };
/** Artboard E: panggilan terakhir gagal. */
export const Bermasalah: Story = { args: { config: problemConfig } };
/** Restore ke server dengan AI_SECRET_KEY berbeda. */
export const KeyTidakTerbaca: Story = { args: { config: unreadableKeyConfig } };
export const Memproses: Story = { args: { config: inactiveConfig, busy: true } };
