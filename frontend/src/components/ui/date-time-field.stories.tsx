import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";

import { DateTimeField } from "./date-time-field";

function Demo(props: Omit<React.ComponentProps<typeof DateTimeField>, "value" | "onChange">) {
  const [value, setValue] = useState<string | null>("2026-11-20T00:00:00Z");
  return <DateTimeField {...props} value={value} onChange={setValue} />;
}

const meta = {
  title: "UI/DateTimeField",
  component: Demo,
  args: {
    id: "start",
    label: "Mulai",
    hint: "Penanda saja, tidak membuka/menutup room otomatis",
  },
} satisfies Meta<typeof Demo>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};
export const WithError: Story = {
  args: { id: "end", label: "Tutup", error: "Waktu tutup harus setelah waktu mulai" },
};
export const Disabled: Story = { args: { disabled: true } };
