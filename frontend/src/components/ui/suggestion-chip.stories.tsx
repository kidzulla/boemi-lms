import type { Meta, StoryObj } from "@storybook/react-vite";

import { SuggestionChip } from "./suggestion-chip";

const meta = {
  title: "UI/SuggestionChip",
  component: SuggestionChip,
  args: { label: "SPLDV metode eliminasi" },
} satisfies Meta<typeof SuggestionChip>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Hanya menampilkan saran. */
export const HanyaBaca: Story = {};
/** Tombol "Pakai saran" yang mengisi Bab atau subbab. */
export const BisaDipilih: Story = { args: { onPick: () => undefined } };
/** Pilihan lain sedang diproses (dialog Sebagian relevan). */
export const Nonaktif: Story = { args: { onPick: () => undefined, disabled: true } };
export const TeksPanjang: Story = {
  args: {
    label:
      "Sistem persamaan linear dua variabel dengan metode substitusi, eliminasi, dan gabungan untuk soal cerita",
    onPick: () => undefined,
  },
};
