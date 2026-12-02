import type { Meta, StoryObj } from "@storybook/react-vite";

import { AlertSoundToggle } from "./AlertSoundToggle";
import { ProctorTopBar } from "./ProctorTopBar";

const meta = {
  title: "Monitor/ProctorTopBar",
  component: ProctorTopBar,
  args: {
    schoolName: "SMP Nusantara 1",
    fullName: "Agus Wibowo",
    onLogout: () => undefined,
    mobileActions: <AlertSoundToggle on onToggle={() => undefined} variant="icon" />,
  },
} satisfies Meta<typeof ProctorTopBar>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};
export const NamaSekolahPanjang: Story = {
  args: { schoolName: "Sekolah Menengah Pertama Negeri 12 Kota Bandung Barat" },
};
export const Keluar: Story = { args: { loggingOut: true } };
/** Lebar HP: subjudul "Mode pengawas · {nama}", ikon bunyi + Keluar. */
export const HP: Story = { globals: { viewport: { value: "mobile1" } } };
