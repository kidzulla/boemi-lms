import type { Meta, StoryObj } from "@storybook/react-vite";

import { CreateRoomSteps } from "./CreateRoomSteps";

const meta = {
  title: "Teacher/CreateRoomSteps",
  component: CreateRoomSteps,
  args: { current: 1 },
  decorators: [
    (Story) => (
      <div className="max-w-80">
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof CreateRoomSteps>;

export default meta;
type Story = StoryObj<typeof meta>;

export const LangkahDetail: Story = {};
export const LangkahPratinjau: Story = { args: { current: 3 } };
