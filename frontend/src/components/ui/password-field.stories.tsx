import type { Meta, StoryObj } from "@storybook/react-vite";

import { PasswordField } from "./password-field";

const meta = {
  title: "UI/PasswordField",
  component: PasswordField,
  args: { id: "password", label: "Password", defaultValue: "rahasia-kuat" },
} satisfies Meta<typeof PasswordField>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Tersembunyi + ikon mata "Tampilkan password". Klik ikon untuk state terlihat. */
export const Hidden: Story = {};
export const WithHint: Story = { args: { defaultValue: "", hint: "Minimal 8 karakter." } };
export const WithError: Story = {
  args: { defaultValue: "pendek", error: "Password minimal 8 karakter." },
};
export const Disabled: Story = { args: { disabled: true } };
/** Form akun yang diisi super admin: password terlihat sejak awal, ikon mata menyembunyikan. */
export const VisibleByDefault: Story = {
  args: { initiallyVisible: true, hint: "Minimal 8 karakter." },
};
