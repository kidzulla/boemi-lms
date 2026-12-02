import type { Meta, StoryObj } from "@storybook/react-vite";

import { HistoryEmpty } from "./HistoryEmpty";

const meta = {
  title: "Student/HistoryEmpty",
  component: HistoryEmpty,
  args: { layout: "phone" },
  decorators: [
    (Story) => (
      <div className="mx-auto max-w-4xl bg-surface-muted p-4">
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof HistoryEmpty>;

export default meta;
type Story = StoryObj<typeof meta>;

export const HP: Story = {};
export const Desktop: Story = { args: { layout: "desktop" } };
