import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";

import { FilterChips } from "./filter-chips";

const options = [
  { value: "active", label: "Aktif", count: 12 },
  { value: "archived", label: "Diarsipkan", count: 3 },
];

function Controlled({ initial, variant }: { initial: string; variant?: "default" | "pill" }) {
  const [value, setValue] = useState(initial);
  return (
    <FilterChips
      options={options}
      value={value}
      onChange={setValue}
      label="Filter status kelas"
      variant={variant}
    />
  );
}

const meta = {
  title: "UI/FilterChips",
  component: Controlled,
  args: { initial: "active" },
} satisfies Meta<typeof Controlled>;

export default meta;
type Story = StoryObj<typeof meta>;

export const ActiveSelected: Story = {};
export const ArchivedSelected: Story = { args: { initial: "archived" } };
export const Pill: Story = { args: { variant: "pill" } };
