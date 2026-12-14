import type { Meta, StoryObj } from "@storybook/react-vite";
import { screen, userEvent } from "storybook/test";

import { ReviewDraftCard } from "./ReviewDraftCard";
import { drafts, figureDraft, figureDraftWithoutImage, longDraft } from "./fixtures";

const noop = () => undefined;
const meta = {
  title: "Teacher/AI/ReviewDraftCard",
  component: ReviewDraftCard,
  args: {
    number: 1,
    draft: drafts[0] ?? longDraft,
    decision: "undecided",
    onToggleAccept: noop,
    onEdit: noop,
    onCancelEdit: noop,
    onApply: noop,
    onDiscard: noop,
    onRestore: noop,
  },
} satisfies Meta<typeof ReviewDraftCard>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Frame 6A. */
export const BelumDiputuskan: Story = {};
export const Diterima: Story = { args: { decision: "accepted" } };
export const Diubah: Story = { args: { decision: "modified" } };
/** Dilipat, bisa dikembalikan. */
export const Dibuang: Story = { args: { decision: "discarded" } };
/** Frame 6B. */
export const ModeUbah: Story = { args: { editing: true } };
/** Galat validasi: teks soal dikosongkan lalu Pakai perubahan. */
export const GalatUbah: Story = {
  args: { editing: true },
  play: async () => {
    await userEvent.clear(screen.getByLabelText("Teks soal"));
    await userEvent.click(screen.getByRole("button", { name: "Pakai perubahan" }));
  },
};
/** S20: draf bergambar, dengan peringatan dan tombol Hapus gambar. */
export const Bergambar: Story = { args: { draft: figureDraft, onRemoveImage: noop } };
/** S20: setelah Hapus gambar, kartu kembali seperti draf tanpa gambar. */
export const GambarDihapus: Story = { args: { draft: figureDraftWithoutImage } };
/** S20: Mode Ubah mempertahankan gambar. */
export const ModeUbahBergambar: Story = { args: { draft: figureDraft, editing: true } };
/** Teks 2.000 karakter dan opsi 500 karakter tidak dipotong. */
export const TeksPanjang: Story = { args: { draft: longDraft } };
