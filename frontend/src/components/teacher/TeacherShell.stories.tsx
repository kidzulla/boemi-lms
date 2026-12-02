import type { Meta, StoryObj } from "@storybook/react-vite";

import { TeacherStoryFrame } from "./story-frame";
import { TeacherTopBar } from "./TeacherShell";

function Page({ title }: { title: string }) {
  return <h1 className="text-2xl font-semibold text-text">{title}</h1>;
}

const meta = {
  title: "Teacher/TeacherShell",
  component: TeacherStoryFrame,
  parameters: { layout: "fullscreen" },
  args: { path: "/guru/room", children: <Page title="Daftar Room" /> },
} satisfies Meta<typeof TeacherStoryFrame>;

export default meta;
type Story = StoryObj<typeof meta>;

export const DaftarRoomActive: Story = {};
export const BuatRoomActive: Story = {
  args: { path: "/guru/room/baru", children: <Page title="Buat Room" /> },
};
export const RoomPageKeepsListActive: Story = {
  args: { path: "/guru/room/123/soal", children: <Page title="Tulis Soal" /> },
};
/** S12: menu "Mode pengawas" aktif di `/guru/pengawas`. */
export const ModePengawasActive: Story = {
  args: { path: "/guru/pengawas", children: <Page title="Mode pengawas" /> },
};
export const MobileModePengawas: Story = {
  args: { path: "/guru/pengawas", children: <Page title="Mode pengawas" /> },
  globals: { viewport: { value: "mobile1" } },
};
export const Mobile: Story = {
  globals: { viewport: { value: "mobile1" } },
};

export const TopBarWithLogo: StoryObj<typeof TeacherTopBar> = {
  render: () => (
    <TeacherTopBar
      schoolName="SMP Nusantara Bandung"
      logoUrl="https://placehold.co/64x64/png"
      fullName="Sari Wulandari"
      subjects={["IPA", "Informatika"]}
      onLogout={() => undefined}
    />
  ),
};
export const TopBarInitialsLoadingSubjects: StoryObj<typeof TeacherTopBar> = {
  render: () => (
    <TeacherTopBar
      schoolName="SMP Nusantara Bandung"
      fullName="Sari Wulandari"
      onLogout={() => undefined}
    />
  ),
};
export const TopBarLoggingOut: StoryObj<typeof TeacherTopBar> = {
  render: () => (
    <TeacherTopBar
      schoolName="Sekolah Menengah Pertama Negeri 1 Nama Sangat Panjang"
      fullName="Sari Wulandari"
      subjects={["IPA", "Informatika", "Matematika"]}
      onLogout={() => undefined}
      loggingOut
    />
  ),
};
