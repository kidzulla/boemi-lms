import type { Meta, StoryObj } from "@storybook/react-vite";

import { ActivateRoomDialog, CloseRoomDialog } from "./RoomDialogs";
import { storyRoom } from "./story-fixtures";

const meta = {
  title: "Teacher/RoomDialogs",
  component: ActivateRoomDialog,
  args: {
    open: true,
    onOpenChange: () => undefined,
    room: storyRoom({ status: "draft" }),
    questionCount: 10,
    allKeyed: true,
    onConfirm: () => undefined,
  },
} satisfies Meta<typeof ActivateRoomDialog>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Aktifkan: Story = {};
export const Mengaktifkan: Story = { args: { processing: true } };
export const AdaSoalTanpaKunci: Story = {
  args: { allKeyed: false, room: storyRoom({ target_classes: [], shuffle_options: false }) },
};

export const Tutup: StoryObj<typeof CloseRoomDialog> = {
  render: () => (
    <CloseRoomDialog
      open
      onOpenChange={() => undefined}
      running={4}
      notStarted={1}
      onConfirm={() => undefined}
    />
  ),
};
export const TutupTanpaYangMengerjakan: StoryObj<typeof CloseRoomDialog> = {
  render: () => (
    <CloseRoomDialog
      open
      onOpenChange={() => undefined}
      running={0}
      notStarted={0}
      onConfirm={() => undefined}
    />
  ),
};
export const Menutup: StoryObj<typeof CloseRoomDialog> = {
  render: () => (
    <CloseRoomDialog
      open
      onOpenChange={() => undefined}
      running={4}
      notStarted={1}
      processing
      onConfirm={() => undefined}
    />
  ),
};
