import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";

import { SAMPLE_COLORS } from "@/lib/branding/sample-colors";
import { BrandColorField } from "./brand-color-field";

function Controlled({ initial, error }: { initial: string; error?: string }) {
  const [value, setValue] = useState(initial);
  return <BrandColorField value={value} onChange={setValue} error={error} />;
}

const meta = {
  title: "UI/BrandColorField",
  component: Controlled,
  args: { initial: SAMPLE_COLORS.green },
} satisfies Meta<typeof Controlled>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Valid: Story = { args: { initial: SAMPLE_COLORS.blue } };
export const LowContrast: Story = { args: { initial: SAMPLE_COLORS.lowContrast } };
export const PresetSelected: Story = { args: { initial: SAMPLE_COLORS.green } };
export const ServerError: Story = {
  args: {
    initial: SAMPLE_COLORS.blue,
    error: "Warna ini terlalu terang/gelap untuk dibaca. Pilih warna lain.",
  },
};
