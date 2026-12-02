import type { Meta, StoryObj } from "@storybook/react-vite";

import { ConfirmDialog } from "./confirm-dialog";

const meta = {
  title: "UI/ConfirmDialog",
  component: ConfirmDialog,
  args: {
    open: true,
    onOpenChange: () => undefined,
    onConfirm: () => undefined,
    title: "Arsipkan kelas 7A?",
    description:
      "Kelas yang diarsipkan tidak muncul di pilihan, tetapi riwayat nilainya tetap utuh.",
    confirmLabel: "Arsipkan",
  },
} satisfies Meta<typeof ConfirmDialog>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};
export const Destructive: Story = {
  args: {
    title: "Nonaktifkan Budi Santoso?",
    description: "Akun tidak bisa login, riwayat dan nilai tetap tersimpan.",
    confirmLabel: "Nonaktifkan",
    destructive: true,
  },
};
export const Processing: Story = {
  args: { confirmLabel: "Arsipkan", processing: true },
};
