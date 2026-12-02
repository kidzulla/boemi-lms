import type { Meta, StoryObj } from "@storybook/react-vite";

import { AddRoomDialog } from "./AddRoomDialog";
import { ROOM_A } from "./fixtures";
import { RemoveRoomDialog } from "./RemoveRoomDialog";

/** `AddRoomDialog` (Tambah room) dan `RemoveRoomDialog` (Berhenti mengawasi). */
const meta = {
  title: "Monitor/Dialogs",
  component: AddRoomDialog,
  args: {
    open: true,
    onOpenChange: () => undefined,
    onSubmit: () => undefined,
  },
} satisfies Meta<typeof AddRoomDialog>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Kosong; terbuka otomatis saat belum ada room. */
export const TambahKosong: Story = {};
export const TambahMengetik: Story = { args: { defaultCode: "K7M4" } };
export const TambahMemeriksa: Story = { args: { defaultCode: "K7M4QX", pending: true } };
export const TambahTidakTersedia: Story = {
  args: { defaultCode: "ZZZZZZ", error: "Room tidak tersedia" },
};
/** HP: bottom sheet tanpa tombol Batal. */
export const TambahHP: Story = {
  args: { placement: "bottom" },
  globals: { viewport: { value: "mobile1" } },
};

export const BerhentiMengawasi: StoryObj<typeof RemoveRoomDialog> = {
  render: () => (
    <RemoveRoomDialog
      room={{ code: ROOM_A.code, title: ROOM_A.title }}
      onOpenChange={() => undefined}
      onConfirm={() => undefined}
    />
  ),
};
export const BerhentiMengawasiHP: StoryObj<typeof RemoveRoomDialog> = {
  ...BerhentiMengawasi,
  globals: { viewport: { value: "mobile1" } },
};
