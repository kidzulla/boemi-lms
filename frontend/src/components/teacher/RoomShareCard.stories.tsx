import type { Meta, StoryObj } from "@storybook/react-vite";

import { RoomDetailCard, RoomShareCard } from "./RoomShareCard";
import { storyRoom } from "./story-fixtures";

const meta = {
  title: "Teacher/RoomShareCard",
  component: RoomShareCard,
  args: { room: storyRoom(), origin: "https://ujian.sekolah.sch.id" },
} satisfies Meta<typeof RoomShareCard>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};
export const RoomIdTersalin: Story = { args: { initialCopied: "id" } };
export const LinkTersalin: Story = { args: { initialCopied: "link" } };
export const TanpaKelasSasaran: Story = { args: { room: storyRoom({ target_classes: [] }) } };

export const Detail: StoryObj<typeof RoomDetailCard> = {
  render: () => <RoomDetailCard room={storyRoom()} />,
};
export const DetailTanpaJadwal: StoryObj<typeof RoomDetailCard> = {
  render: () => (
    <RoomDetailCard
      room={storyRoom({
        start_label_at: null,
        end_label_at: null,
        shuffle_questions: false,
        shuffle_options: false,
      })}
    />
  ),
};
