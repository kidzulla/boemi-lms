import type { Meta, StoryObj } from "@storybook/react-vite";
import { screen, userEvent } from "storybook/test";

import { ApiError } from "@/api/client";
import { ChangeKeyDialog, type ChangeKeyDialogProps } from "./ChangeKeyDialog";

const accept: ChangeKeyDialogProps["onSubmit"] = async () => undefined;

const meta = {
  title: "Admin/AI/ChangeKeyDialog",
  component: ChangeKeyDialog,
  args: { open: true, onOpenChange: () => undefined, onSubmit: accept },
} satisfies Meta<typeof ChangeKeyDialog>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Artboard H: kosong, tombol Uji dan simpan nonaktif. */
export const Kosong: Story = {};

/** Key baru ditolak penyedia: key lama tetap dipakai. */
export const KeyDitolak: Story = {
  args: {
    onSubmit: async () => {
      throw new ApiError(422, {
        code: "AI_CONNECTION_FAILED",
        message: "API key tidak diterima penyedia. Periksa lagi key-nya.",
        reason: "invalid_key",
      });
    },
  },
  play: async () => {
    await userEvent.type(await screen.findByLabelText("API key"), "kunci-contoh-yang-ditolak");
    await userEvent.click(screen.getByRole("button", { name: "Uji dan simpan" }));
  },
};

export const SedangMenguji: Story = {
  args: { onSubmit: () => new Promise<void>(() => undefined) },
  play: async () => {
    await userEvent.type(await screen.findByLabelText("API key"), "kunci-contoh-baru");
    await userEvent.click(screen.getByRole("button", { name: "Uji dan simpan" }));
  },
};
