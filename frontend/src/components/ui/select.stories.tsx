import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";

import { Select, type SelectProps } from "./select";

const options = [
  { value: "2025/2026", label: "2025/2026" },
  { value: "2026/2027", label: "2026/2027" },
];

function Controlled(props: Omit<SelectProps, "value" | "onValueChange"> & { value?: string }) {
  const [value, setValue] = useState<string | undefined>(props.value);
  return <Select {...props} value={value} onValueChange={setValue} />;
}

const meta = {
  title: "UI/Select",
  component: Controlled,
  args: { id: "year", label: "Tahun ajaran", options, placeholder: "Pilih tahun ajaran" },
} satisfies Meta<typeof Controlled>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = { args: { value: "2026/2027" } };
export const Placeholder: Story = {};
export const WithHint: Story = { args: { hint: "Tahun ajaran dimulai Juli." } };
export const WithError: Story = { args: { error: "Wajib diisi" } };
export const Disabled: Story = { args: { value: "2026/2027", disabled: true } };
