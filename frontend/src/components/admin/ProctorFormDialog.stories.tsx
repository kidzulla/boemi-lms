import type { Meta, StoryObj } from "@storybook/react-vite";
import { screen, userEvent } from "storybook/test";

import { ApiError, type ProctorItem } from "@/api/client";
import { ProctorFormDialog } from "./ProctorFormDialog";

const proctor: ProctorItem = {
  id: "p1",
  full_name: "Agus Wibowo",
  username: "agus.wibowo",
  status: "active",
  created_at: "2026-11-01T00:00:00Z",
  last_login_at: "2026-11-21T00:41:00Z",
};

const meta = {
  title: "Admin/ProctorFormDialog",
  component: ProctorFormDialog,
  args: {
    open: true,
    onOpenChange: () => undefined,
    onSubmit: async () => proctor,
    onSuccess: () => undefined,
  },
} satisfies Meta<typeof ProctorFormDialog>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Tambah pengawas: kosong, password tampil sejak awal. */
export const Add: Story = {};

/** Ubah pengawas: tanpa kolom password (reset lewat menu titik tiga). */
export const Edit: Story = { args: { editing: proctor } };

/** Simpan tanpa isi: pesan per kolom (desain S2). */
export const RequiredFields: Story = {
  play: async () => {
    await userEvent.click(await screen.findByRole("button", { name: "Simpan pengawas" }));
  },
};

/** Username bentrok dan password terlalu pendek ditolak server. */
export const UsernameTaken: Story = {
  args: {
    onSubmit: async () => {
      throw new ApiError(422, {
        code: "VALIDATION_ERROR",
        message: "Periksa isian.",
        fields: [{ field: "username", message: "Username sudah dipakai. Pilih username lain." }],
      });
    },
  },
  play: async () => {
    await userEvent.type(await screen.findByLabelText("Nama lengkap"), "Agus Wibowo");
    await userEvent.type(screen.getByLabelText("Password"), "awas-ujian-27");
    await userEvent.click(screen.getByRole("button", { name: "Simpan pengawas" }));
  },
};

export const WeakPassword: Story = {
  play: async () => {
    await userEvent.type(await screen.findByLabelText("Nama lengkap"), "Agus Wibowo");
    await userEvent.type(screen.getByLabelText("Password"), "1234");
    await userEvent.click(screen.getByRole("button", { name: "Simpan pengawas" }));
  },
};
