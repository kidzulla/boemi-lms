import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";

import { NumberStepper } from "./number-stepper";

function Demo({
  initial = 4,
  ...props
}: Omit<React.ComponentProps<typeof NumberStepper>, "value" | "onChange"> & { initial?: number }) {
  const [value, setValue] = useState(initial);
  return <NumberStepper {...props} value={value} onChange={setValue} />;
}

const meta = {
  title: "UI/NumberStepper",
  component: Demo,
  args: { id: "limit", label: "Batas pelanggaran fokus", min: 2, max: 10 },
} satisfies Meta<typeof Demo>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};
export const AtMinimum: Story = { args: { initial: 2 } };
export const AtMaximum: Story = { args: { initial: 10 } };
export const Invalid: Story = { args: { invalid: true } };
export const Disabled: Story = { args: { disabled: true } };
