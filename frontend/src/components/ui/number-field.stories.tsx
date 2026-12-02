import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";

import { NumberField } from "./number-field";

function Demo(props: Omit<React.ComponentProps<typeof NumberField>, "value" | "onChange">) {
  const [value, setValue] = useState<number | null>(60);
  return <NumberField {...props} value={value} onChange={setValue} />;
}

const meta = {
  title: "UI/NumberField",
  component: Demo,
  args: { id: "duration", label: "Durasi", unit: "menit", min: 5, max: 240, hint: "5–240 menit" },
} satisfies Meta<typeof Demo>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};
export const WithError: Story = { args: { error: "Durasi 5–240 menit" } };
export const Disabled: Story = { args: { disabled: true } };
