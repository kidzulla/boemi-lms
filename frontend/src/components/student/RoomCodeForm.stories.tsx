import type { Meta, StoryObj } from "@storybook/react-vite";

import { RoomCodeForm } from "./RoomCodeForm";

const meta = {
  title: "Student/RoomCodeForm",
  component: RoomCodeForm,
  args: { onSubmit: () => undefined, variant: "inline" },
  decorators: [
    (Story) => (
      <div className="max-w-sm bg-surface-muted p-4">
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof RoomCodeForm>;

export default meta;
type Story = StoryObj<typeof meta>;

export const DesktopKosong: Story = {};
export const DesktopRoomTidakTersedia: Story = {
  args: { defaultCode: "K7M4QX", error: "Room tidak tersedia" },
};
export const SheetHPKosong: Story = { args: { variant: "sheet" } };
export const SheetHPSudahMengerjakan: Story = {
  args: { variant: "sheet", defaultCode: "K7M4QX", error: "Kamu sudah mengerjakan ujian ini" },
};
export const Memeriksa: Story = { args: { defaultCode: "K7M4QX", pending: true } };
