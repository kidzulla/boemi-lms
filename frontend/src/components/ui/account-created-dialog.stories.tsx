import type { Meta, StoryObj } from "@storybook/react-vite";
import { screen, userEvent } from "storybook/test";

import { AccountCreatedDialog } from "./account-created-dialog";

const meta = {
  title: "UI/AccountCreatedDialog",
  component: AccountCreatedDialog,
  args: {
    open: true,
    onOpenChange: () => undefined,
    onPrimary: () => undefined,
    onSecondary: () => undefined,
    kind: "teacher",
    account: { full_name: "Budi Santoso", username: "budi.santoso", password: "guru-7a-2026" },
  },
} satisfies Meta<typeof AccountCreatedDialog>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Teacher: Story = {};
export const Student: Story = {
  args: {
    kind: "student",
    account: {
      full_name: "Adinda Putri",
      username: "adinda.putri",
      password: "siswa7a2026",
      class_name: "7A",
      nisn: "0051234567",
    },
  },
};
/** Pengawas (S10, FR-54): baris Peran, aksi "Tambah pengawas lain" / "Selesai". */
export const Proctor: Story = {
  args: {
    kind: "proctor",
    account: { full_name: "Agus Wibowo", username: "agus.wibowo", password: "awas-ujian-27" },
  },
};
/** Siswa tanpa NISN (belum diketahui, diisi nanti lewat Ubah). */
export const StudentWithoutNisn: Story = {
  args: {
    kind: "student",
    account: {
      full_name: "Adinda Putri",
      username: "adinda.putri",
      password: "siswa7a2026",
      class_name: "7A",
    },
  },
};
/** Klik "Salin data login": label berubah menjadi "Tersalin" selama 2 detik. */
export const CopiedState: Story = {
  play: async () => {
    await userEvent.click(await screen.findByRole("button", { name: "Salin data login" }));
  },
};
