import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";

import { DateRangePicker, type DateRangePickerProps, type ScheduleValue } from "./DateRangePicker";

const TODAY = new Date(2026, 10, 16);

function Demo(
  props: Omit<DateRangePickerProps, "onChange" | "start" | "end"> & Partial<ScheduleValue>,
) {
  const [value, setValue] = useState<ScheduleValue>({
    start_label_at: props.start_label_at ?? null,
    end_label_at: props.end_label_at ?? null,
  });
  return (
    <div className="max-w-3xl">
      <DateRangePicker
        {...props}
        start={value.start_label_at}
        end={value.end_label_at}
        onChange={setValue}
      />
    </div>
  );
}

const meta = {
  title: "Teacher/DateRangePicker",
  component: Demo,
  args: { label: "Jadwal mulai – tutup", today: TODAY },
} satisfies Meta<typeof Demo>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Kosong: Story = {};
export const Terisi: Story = {
  args: {
    start_label_at: new Date(2026, 10, 18, 8, 0).toISOString(),
    end_label_at: new Date(2026, 10, 18, 9, 30).toISOString(),
  },
};
export const TerbukaSatuHari: Story = {
  args: { ...Terisi.args, defaultOpen: true },
};
export const TerbukaBedaHari: Story = {
  args: {
    start_label_at: new Date(2026, 10, 18, 8, 0).toISOString(),
    end_label_at: new Date(2026, 10, 20, 15, 0).toISOString(),
    defaultOpen: true,
  },
};
export const ErrorServer: Story = {
  args: { ...Terisi.args, error: "Waktu tutup harus setelah waktu mulai" },
};
export const Disabled: Story = { args: { ...Terisi.args, disabled: true } };
