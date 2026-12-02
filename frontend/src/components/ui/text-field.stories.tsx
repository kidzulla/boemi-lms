import type { Meta, StoryObj } from "@storybook/react-vite";

import { TextField } from "./text-field";

const meta = {
  title: "UI/TextField",
  component: TextField,
  args: { id: "username", label: "Username", placeholder: "mis. budi.7a" },
} satisfies Meta<typeof TextField>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};
export const WithHint: Story = {
  args: { hint: "Huruf kecil, angka, titik, garis bawah, atau strip." },
};
export const WithError: Story = {
  args: {
    defaultValue: "Budi 7A",
    error: "Username hanya huruf kecil, angka, titik, garis bawah, atau strip",
  },
};
export const Disabled: Story = { args: { defaultValue: "admin", disabled: true } };
