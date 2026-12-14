import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";

import { SegmentedControl } from "./segmented-control";

const options = [
  { value: "easy", label: "Mudah" },
  { value: "medium", label: "Sedang" },
  { value: "hard", label: "Sulit" },
];

const meta = {
  title: "UI/SegmentedControl",
  component: SegmentedControl,
  args: { label: "Tingkat kesulitan", options, value: "medium", onChange: () => undefined },
  render: function Render(args) {
    const [value, setValue] = useState(args.value);
    return <SegmentedControl {...args} value={value} onChange={setValue} />;
  },
} satisfies Meta<typeof SegmentedControl>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Panah kiri/kanan memindahkan pilihan; pilihan aktif diberi ikon centang. */
export const Default: Story = {};
export const Nonaktif: Story = { args: { disabled: true } };
/** Satu pilihan tidak tersedia: dilewati panah dan tidak bisa diklik. */
export const SatuPilihanNonaktif: Story = {
  args: {
    label: "Format file",
    value: "docx",
    options: [
      { value: "pdf", label: "PDF", disabled: true },
      { value: "docx", label: "Word (.docx)" },
    ],
  },
};
