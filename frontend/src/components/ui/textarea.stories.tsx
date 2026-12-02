import type { Meta, StoryObj } from "@storybook/react-vite";

import { TextareaField } from "./textarea";

const meta = {
  title: "UI/TextareaField",
  component: TextareaField,
  args: { id: "welcome", label: "Teks sambutan halaman login", maxLength: 280 },
} satisfies Meta<typeof TextareaField>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = { args: { counter: "0 / 280" } };
export const WithError: Story = { args: { error: "Maksimal 280 karakter.", counter: "281 / 280" } };
export const Disabled: Story = { args: { disabled: true, defaultValue: "Selamat datang" } };
