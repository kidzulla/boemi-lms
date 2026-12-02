import type { Meta, StoryObj } from "@storybook/react-vite";
import { Eye, Play } from "lucide-react";

import { Button } from "@/components/ui/button";
import { StatusBadge } from "@/components/ui/status-badge";
import { RouterStub } from "@/test/router";
import { PageHead } from "./PageHead";

const meta = {
  title: "Teacher/PageHead",
  component: PageHead,
  decorators: [
    (Story) => (
      <RouterStub>
        <Story />
      </RouterStub>
    ),
  ],
  args: { title: "Daftar Room", description: "Semua room ujian milikmu di semester ini." },
} satisfies Meta<typeof PageHead>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Simple: Story = {
  args: { actions: <Button>Buat Room</Button> },
};
export const RoomWithMeta: Story = {
  args: {
    title: "Kuis Sistem Pencernaan",
    description: undefined,
    crumbs: [{ label: "Daftar Room", to: "/guru/room" }, { label: "Kuis Sistem Pencernaan" }],
    badge: <StatusBadge kind="draft" />,
    meta: ["IPA · 8B", "10 soal", "40 menit", "Room ID K7M4QX"],
    actions: (
      <>
        <Button variant="secondary">
          <Eye aria-hidden="true" />
          Pratinjau
        </Button>
        <Button>
          <Play aria-hidden="true" />
          Aktifkan room
        </Button>
      </>
    ),
  },
};
