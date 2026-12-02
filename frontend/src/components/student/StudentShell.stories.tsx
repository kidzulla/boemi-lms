import type { Meta, StoryObj } from "@storybook/react-vite";

import { RouterStub } from "@/test/router";
import { StudentTopBar } from "./StudentShell";

const meta = {
  title: "Student/StudentTopBar",
  component: StudentTopBar,
  parameters: { layout: "fullscreen" },
  args: {
    schoolName: "SMP Nusantara 1",
    fullName: "Dimas Pratama",
    onLogout: () => undefined,
  },
  decorators: [
    (Story) => (
      <RouterStub>
        <Story />
      </RouterStub>
    ),
  ],
} satisfies Meta<typeof StudentTopBar>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Beranda: Story = {};
export const DenganLogo: Story = {
  args: {
    logoUrl:
      "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='64' height='64'><circle cx='32' cy='32' r='32' fill='%23dbe6fe'/></svg>",
  },
};
export const NamaSekolahPanjang: Story = {
  args: { schoolName: "Sekolah Menengah Pertama Negeri 1 Nusantara Raya Kabupaten Contoh" },
};
export const HalamanTurunanKembali: Story = {
  args: { back: { label: "Kembali" }, hideLogout: true },
};
export const SedangKeluar: Story = { args: { loggingOut: true } };
