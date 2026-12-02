import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";

import type { RoomClass } from "@/api/client";
import { CLASS_HINT } from "./RoomForm";
import { ClassMultiSelect, type ClassMultiSelectProps } from "./ClassMultiSelect";

const classes: RoomClass[] = ["7A", "7B", "7C", "7D", "8A", "8B", "8C", "8D", "9A"].map((n) => ({
  id: n,
  name: n,
  academic_year: "2026/2027",
}));

function Demo(props: Omit<ClassMultiSelectProps, "onChange" | "value"> & { value?: string[] }) {
  const [value, setValue] = useState(props.value ?? []);
  return (
    <div className="max-w-md pb-80">
      <ClassMultiSelect {...props} value={value} onChange={setValue} />
    </div>
  );
}

const meta = {
  title: "Teacher/ClassMultiSelect",
  component: Demo,
  args: { label: "Kelas sasaran (opsional)", classes, hint: CLASS_HINT },
} satisfies Meta<typeof Demo>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Kosong: Story = {};
export const DuaTerpilih: Story = { args: { value: ["8A", "8B"] } };
export const Terbuka: Story = { args: { value: ["8B"], defaultOpen: true } };
export const BelumAdaKelas: Story = { args: { classes: [] } };
export const Error: Story = {
  args: { error: "Pilih kelas yang kamu ampu untuk mata pelajaran ini." },
};
export const Disabled: Story = { args: { value: ["7A"], disabled: true } };
