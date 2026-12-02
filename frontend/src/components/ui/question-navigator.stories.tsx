import type { Meta, StoryObj } from "@storybook/react-vite";

import { QuestionNavigator } from "./question-navigator";

const meta = {
  title: "UI/QuestionNavigator",
  component: QuestionNavigator,
  args: {
    total: 20,
    current: 2,
    answered: new Set([0, 1, 5, 6, 7, 12]),
    onSelect: () => undefined,
  },
  decorators: [
    (Story) => (
      <div className="max-w-sm">
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof QuestionNavigator>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Campuran: Story = {};
export const BelumAda: Story = { args: { answered: new Set(), current: 0 } };
export const SemuaDijawab: Story = {
  args: { answered: new Set(Array.from({ length: 20 }, (_, i) => i)), current: 19 },
};
export const SoalAktifSudahDijawab: Story = { args: { current: 5 } };
