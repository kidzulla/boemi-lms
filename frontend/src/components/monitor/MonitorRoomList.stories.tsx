import type { Meta, StoryObj } from "@storybook/react-vite";

import { ROOM_A, ROOM_B, ROOM_B_CLOSED } from "./fixtures";
import { MonitorRoomList } from "./MonitorRoomList";

const meta = {
  title: "Monitor/MonitorRoomList",
  component: MonitorRoomList,
  args: {
    rooms: [ROOM_A, ROOM_B],
    onRemove: () => undefined,
    onAdd: () => undefined,
  },
} satisfies Meta<typeof MonitorRoomList>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Kartu seragam; nama panjang dipotong + tooltip saat disorot/difokus. */
export const Default: Story = {};
export const RoomDitutup: Story = { args: { rooms: [ROOM_A, ROOM_B_CLOSED] } };
export const MemuatJudul: Story = {
  args: { rooms: [{ ...ROOM_A, title: null, entered_count: 0 }] },
};
/** HP: daftar terlipat (bawaan). */
export const HPTerlipat: Story = {
  args: { layout: "mobile" },
  globals: { viewport: { value: "mobile1" } },
};
export const HPTerbuka: Story = {
  args: { layout: "mobile", defaultOpen: true, rooms: [ROOM_A, ROOM_B_CLOSED] },
  globals: { viewport: { value: "mobile1" } },
};
