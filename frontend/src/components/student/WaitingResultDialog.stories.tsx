import type { Meta, StoryObj } from "@storybook/react-vite";

import { RouterStub } from "@/test/router";
import { WaitingResultDialog } from "./WaitingResultDialog";
import { IN_PROGRESS_ITEM, WAITING_ITEM } from "./history-fixtures";

const meta = {
  title: "Student/WaitingResultDialog",
  component: WaitingResultDialog,
  args: { item: WAITING_ITEM, onClose: () => undefined },
  decorators: [
    (Story) => (
      <RouterStub>
        <Story />
      </RouterStub>
    ),
  ],
} satisfies Meta<typeof WaitingResultDialog>;

export default meta;
type Story = StoryObj<typeof meta>;

export const MenungguHasil: Story = {};
export const MasihDikerjakan: Story = { args: { item: IN_PROGRESS_ITEM } };
export const Tertutup: Story = { args: { item: null } };
