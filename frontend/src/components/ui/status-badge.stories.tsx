import type { Meta, StoryObj } from "@storybook/react-vite";

import { StatusBadge } from "./status-badge";

const meta = {
  title: "UI/StatusBadge",
  component: StatusBadge,
  args: { kind: "active" },
} satisfies Meta<typeof StatusBadge>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Active: Story = {};
export const Inactive: Story = { args: { kind: "inactive" } };
export const Archived: Story = { args: { kind: "archived" } };
export const Warning: Story = { args: { kind: "warning", children: "Belum ada pengampu" } };
export const CustomText: Story = { args: { kind: "active", children: "Terisi" } };
export const Draft: Story = { args: { kind: "draft" } };
export const Closed: Story = { args: { kind: "closed" } };
export const MenungguHasil: Story = { args: { kind: "waiting_result" } };
export const NilaiTersedia: Story = { args: { kind: "score_available" } };
export const TidakMengerjakan: Story = { args: { kind: "not_taken" } };
export const BelumMulai: Story = { args: { kind: "not_started" } };
export const SedangMengerjakan: Story = { args: { kind: "in_progress" } };
export const SudahMengirim: Story = { args: { kind: "submitted" } };
export const PerluDitegur: Story = { args: { kind: "attention" } };
/** Asisten AI (S16): belum ada konfigurasi. */
export const BelumDikonfigurasi: Story = { args: { kind: "not_configured" } };
/** Asisten AI (S16): panggilan terakhir gagal atau key tidak terbaca. */
export const Bermasalah: Story = { args: { kind: "problem" } };
