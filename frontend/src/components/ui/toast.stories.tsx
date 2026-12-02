import type { Meta, StoryObj } from "@storybook/react-vite";

import { Button } from "./button";
import { ToastPreview, ToastProvider, useToast } from "./toast";

const meta = {
  title: "UI/Toast",
  component: ToastPreview,
  args: { title: "Kelas 7A ditambahkan", variant: "success" },
} satisfies Meta<typeof ToastPreview>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Success: Story = {};
export const Error: Story = {
  args: { title: "Tidak bisa terhubung ke server. Coba lagi.", variant: "error" },
};
export const Info: Story = {
  args: {
    title: "Password Budi Santoso sudah diganti",
    description: "Sampaikan password baru langsung ke guru yang bersangkutan.",
    variant: "info",
  },
};
/** Dashboard pengawas (FR-61): siswa yang lolos filter melanggar untuk pertama kali. */
export const Warning: Story = {
  args: {
    title: "Salsabila Putri perlu ditegur",
    description: "8B · K7M4QX · Jendela tidak aktif · 09.14",
    variant: "warning",
  },
};

function Demo() {
  const { toast } = useToast();
  return (
    <div className="flex gap-2">
      <Button onClick={() => toast({ title: "Kelas 7A ditambahkan", variant: "success" })}>
        Sukses
      </Button>
      <Button
        variant="danger"
        onClick={() =>
          toast({ title: "Akun super admin tidak bisa dinonaktifkan.", variant: "error" })
        }
      >
        Gagal
      </Button>
    </div>
  );
}

/** Interaktif: klik tombol untuk memunculkan toast di pojok kanan bawah. */
export const Interactive: Story = {
  render: () => (
    <ToastProvider>
      <Demo />
    </ToastProvider>
  ),
};
