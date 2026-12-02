import type { Meta, StoryObj } from "@storybook/react-vite";

import { QuestionNavigator } from "./question-navigator";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  LiteConfirmDialog,
} from "./lite-dialog";

/** Dialog ringan berbasis `<dialog>` untuk halaman ujian (tanpa Radix, docs/TRD.md 8). */
const meta = {
  title: "UI/LiteDialog",
  component: Dialog,
  args: { open: true, children: null },
} satisfies Meta<typeof Dialog>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Center: Story = {
  render: () => (
    <Dialog open>
      <DialogContent size="lg">
        <DialogHeader>
          <DialogTitle>Gambar soal 3</DialogTitle>
          <DialogDescription>Ketuk di luar atau tombol X untuk menutup.</DialogDescription>
        </DialogHeader>
      </DialogContent>
    </Dialog>
  ),
};

export const BottomSheet: Story = {
  render: () => (
    <Dialog open>
      <DialogContent placement="bottom">
        <DialogHeader>
          <DialogTitle>Nomor soal</DialogTitle>
        </DialogHeader>
        <QuestionNavigator
          total={20}
          current={4}
          answered={new Set([0, 1, 2, 5])}
          onSelect={() => undefined}
        />
      </DialogContent>
    </Dialog>
  ),
};

export const Confirm: Story = {
  render: () => (
    <LiteConfirmDialog
      open
      onOpenChange={() => undefined}
      onConfirm={() => undefined}
      title="Kirim jawaban?"
      description="Masih ada 3 soal belum dijawab. Kirim sekarang?"
      confirmLabel="Kirim"
    />
  ),
};

export const ConfirmProcessing: Story = {
  render: () => (
    <LiteConfirmDialog
      open
      processing
      onOpenChange={() => undefined}
      onConfirm={() => undefined}
      title="Kirim jawaban?"
      description="Semua soal sudah dijawab. Kirim sekarang?"
      confirmLabel="Kirim"
    />
  ),
};
