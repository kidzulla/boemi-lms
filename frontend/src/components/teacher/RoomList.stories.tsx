import type { Meta, StoryObj } from "@storybook/react-vite";

import { EmptyState } from "@/components/ui/empty-state";
import { RouterStub } from "@/test/router";
import { RoomList } from "./RoomList";
import { storyRooms } from "./story-fixtures";

const meta = {
  title: "Teacher/RoomList",
  component: RoomList,
  decorators: [
    (Story) => (
      <RouterStub>
        <Story />
      </RouterStub>
    ),
  ],
  args: {
    rooms: storyRooms,
    empty: <EmptyState title="Belum ada room" description="Buat room pertama." />,
  },
} satisfies Meta<typeof RoomList>;

export default meta;
type Story = StoryObj<typeof meta>;

export const SemuaStatus: Story = {};
export const Mobile: Story = { globals: { viewport: { value: "mobile1" } } };
export const Memuat: Story = { args: { rooms: [], loading: true } };
export const Kosong: Story = { args: { rooms: [] } };
