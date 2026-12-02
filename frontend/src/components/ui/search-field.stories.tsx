import type { Meta, StoryObj } from "@storybook/react-vite";

import { SearchField } from "./search-field";

const meta = {
  title: "UI/SearchField",
  component: SearchField,
  args: { label: "Cari kelas" },
} satisfies Meta<typeof SearchField>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Empty: Story = {};
export const WithValue: Story = { args: { defaultValue: "7A" } };
