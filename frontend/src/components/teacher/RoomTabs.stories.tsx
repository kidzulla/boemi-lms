import type { Meta, StoryObj } from "@storybook/react-vite";

import { RouterStub } from "@/test/router";
import { RoomTabs } from "./RoomTabs";

const meta = {
  title: "Teacher/RoomTabs",
  component: RoomTabs,
  decorators: [
    (Story) => (
      <RouterStub>
        <Story />
      </RouterStub>
    ),
  ],
  args: { roomId: "r-1", current: "progres" },
} satisfies Meta<typeof RoomTabs>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Progres: Story = {};
export const Nilai: Story = { args: { current: "nilai" } };
