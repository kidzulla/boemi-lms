import type { Meta, StoryObj } from "@storybook/react-vite";

import { ROOM_A, ROOM_B, ROOM_B_CLOSED } from "@/components/monitor/fixtures";
import { MonitorRoomList } from "@/components/monitor/MonitorRoomList";
import { MonitorModeBanner } from "./MonitorModeBanner";
import { OwnRoomLink } from "./OwnRoomLink";
import { TeacherStoryFrame } from "./story-frame";

/** Mode pengawas guru (S12, desain G1–G5): banner, tanda "Room milikmu". */
const meta = {
  title: "Teacher/ModePengawas",
  component: TeacherStoryFrame,
  parameters: { layout: "fullscreen" },
  args: { shell: false, children: null },
} satisfies Meta<typeof TeacherStoryFrame>;

export default meta;
type Story = StoryObj<typeof meta>;

const ownLink = (code: string) => (
  <OwnRoomLink roomId={code === ROOM_B.code ? "0190a1b2-0000-7000-8000-000000000b0b" : undefined} />
);

/** Banner di Daftar Room. */
export const BannerDaftarRoom: Story = {
  args: {
    children: (
      <div className="p-6">
        <MonitorModeBanner />
      </div>
    ),
  },
};
export const BannerDaftarRoomHP: Story = {
  ...BannerDaftarRoom,
  globals: { viewport: { value: "mobile1" } },
};

/** Kartu room milik guru sendiri bertanda "Room milikmu · Buka halaman room". */
export const KartuRoomMilikmu: Story = {
  args: {
    children: (
      <div className="p-6">
        <MonitorRoomList
          rooms={[ROOM_A, { ...ROOM_B, own: true }]}
          onRemove={() => undefined}
          onAdd={() => undefined}
          layout="desktop"
          renderOwnLink={ownLink}
        />
      </div>
    ),
  },
};
/** Room milik sendiri yang sudah ditutup tetap bertanda. */
export const KartuRoomMilikmuDitutup: Story = {
  args: {
    children: (
      <div className="p-6">
        <MonitorRoomList
          rooms={[ROOM_A, { ...ROOM_B_CLOSED, own: true }]}
          onRemove={() => undefined}
          onAdd={() => undefined}
          layout="desktop"
          renderOwnLink={ownLink}
        />
      </div>
    ),
  },
};
export const KartuRoomMilikmuHP: Story = {
  args: {
    children: (
      <div className="p-4">
        <MonitorRoomList
          rooms={[ROOM_A, { ...ROOM_B, own: true }]}
          onRemove={() => undefined}
          onAdd={() => undefined}
          layout="mobile"
          defaultOpen
          renderOwnLink={ownLink}
        />
      </div>
    ),
  },
  globals: { viewport: { value: "mobile1" } },
};
/** Daftar room guru belum memuat id: tautan menuju Daftar Room. */
export const TautanTanpaId: Story = {
  args: {
    children: (
      <div className="p-6">
        <OwnRoomLink />
      </div>
    ),
  },
};
