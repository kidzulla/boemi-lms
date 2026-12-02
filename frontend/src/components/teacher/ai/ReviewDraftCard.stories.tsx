import type { Meta, StoryObj } from "@storybook/react-vite";
import { screen, userEvent } from "storybook/test";

import { ReviewDraftCard } from "./ReviewDraftCard";
import { drafts, longDraft } from "./fixtures";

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
/** Teks 2.000 karakter dan opsi 500 karakter tidak dipotong. */
export const TeksPanjang: Story = { args: { draft: longDraft } };
