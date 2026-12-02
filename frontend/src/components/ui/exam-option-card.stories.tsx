import type { Meta, StoryObj } from "@storybook/react-vite";

import { ExamOptionCard } from "./exam-option-card";

const meta = {
  title: "UI/ExamOptionCard",
  component: ExamOptionCard,
  args: {
    letter: "B",
    body: "Hasil dari 12 × 8 adalah 96",
    state: "idle",
    onSelect: () => undefined,
  },
  decorators: [
    (Story) => (
      <div role="radiogroup" className="max-w-md">
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof ExamOptionCard>;

export default meta;
type Story = StoryObj<typeof meta>;

export const BelumDipilih: Story = {};
export const Dipilih: Story = { args: { state: "selected" } };
export const Menyimpan: Story = { args: { state: "saving" } };
export const GagalSimpan: Story = { args: { state: "failed" } };
export const DenganGambar: Story = {
  args: {
    body: null,
    imageUrl:
      "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='240' height='120'><rect width='240' height='120' fill='%23dbe6fe'/></svg>",
    state: "selected",
  },
};
export const Disabled: Story = { args: { state: "selected", disabled: true } };
