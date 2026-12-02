import type { Meta, StoryObj } from "@storybook/react-vite";

import { Banner } from "./banner";
import { Button } from "./button";

const meta = {
  title: "UI/Banner",
  component: Banner,
  args: {
    variant: "info",
    children: "Guru hanya bisa membuat room untuk kelas yang dia ampu.",
  },
} satisfies Meta<typeof Banner>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Info: Story = {};
export const Warning: Story = {
  args: {
    variant: "warning",
    children: "Kelas ini sudah dipakai. Arsipkan saja supaya riwayat nilai tetap aman.",
  },
};
export const WithTitleAndAction: Story = {
  args: {
    title: "Berikutnya: guru pengampu 7A",
    children: "Guru belum bisa membuat room untuk 7A sebelum ada pengampu.",
    action: (
      <Button size="sm" variant="secondary">
        Atur pengampu
      </Button>
    ),
  },
};
export const Success: Story = {
  args: {
    variant: "success",
    title: "Semua 10 soal sudah punya kunci jawaban",
    children: "Room siap diaktifkan. Setelah aktif, soal terkunci dan tidak bisa diubah.",
  },
};
export const Danger: Story = {
  args: {
    variant: "danger",
    title: "Gambar tidak bisa dipakai",
    children: "usus-besar.heic. Format HEIC belum didukung. Pakai JPG, PNG, atau WebP.",
  },
};
