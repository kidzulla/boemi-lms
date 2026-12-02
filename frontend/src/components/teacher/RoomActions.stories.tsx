import type { Meta, StoryObj } from "@storybook/react-vite";

import { RoomActions } from "./RoomActions";

const meta = {
  title: "Teacher/RoomActions",
  component: RoomActions,
  args: { onAction: () => undefined },
  decorators: [
    (Story) => (
      <div className="flex flex-wrap gap-2">
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof RoomActions>;

export default meta;
type Story = StoryObj<typeof meta>;

const progress = { started: 0, submitted: 0, expected: 30, participants: 30 };

export const Draft: Story = {
  args: { room: { status: "draft", question_count: 5, progress } },
};
export const DraftWithoutQuestions: Story = {
  args: { room: { status: "draft", question_count: 0, progress } },
};
export const ActiveWithoutAttempts: Story = {
  args: { room: { status: "active", question_count: 5, progress } },
};
export const ActiveWithAttempts: Story = {
  args: {
    room: { status: "active", question_count: 5, progress: { ...progress, started: 12 } },
  },
};
export const Closed: Story = {
  args: { room: { status: "closed", question_count: 5, progress: { ...progress, started: 30 } } },
};
export const Processing: Story = {
  args: { room: { status: "active", question_count: 5, progress }, processing: "close" },
};
