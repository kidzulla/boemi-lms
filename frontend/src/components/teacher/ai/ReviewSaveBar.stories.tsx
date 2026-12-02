import type { Meta, StoryObj } from "@storybook/react-vite";

import { AI_SAVE_LOCKED } from "@/lib/teacher";

import { ReviewSaveBar } from "./ReviewSaveBar";

const meta = {
  title: "Teacher/AI/ReviewSaveBar",
  component: ReviewSaveBar,
  args: { acceptedCount: 0, startNumber: 13, onSave: () => undefined },
} satisfies Meta<typeof ReviewSaveBar>;

export default meta;
type Story = StoryObj<typeof meta>;

export const BelumAdaDiterima: Story = {};
export const SembilanDiterima: Story = { args: { acceptedCount: 9 } };
export const Menyimpan: Story = { args: { acceptedCount: 9, saving: true } };
/** Frame 7G. */
export const RoomTerkunci: Story = {
  args: { acceptedCount: 9, disabledReason: AI_SAVE_LOCKED },
};
/** Frame 7H. */
export const MelebihiKapasitas: Story = {
  args: {
    acceptedCount: 9,
    disabledReason:
      "Room ini hanya bisa menampung 5 soal lagi. Buang 4 soal yang diterima agar bisa disimpan.",
  },
};
