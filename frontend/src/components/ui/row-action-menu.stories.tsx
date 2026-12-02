import type { Meta, StoryObj } from "@storybook/react-vite";
import { Archive, Pencil, Trash2 } from "lucide-react";

import { RowActionMenu } from "./row-action-menu";

const items = [
  { label: "Ubah", icon: Pencil, onSelect: () => undefined },
  { label: "Arsipkan", icon: Archive, onSelect: () => undefined },
];

const meta = {
  title: "UI/RowActionMenu",
  component: RowActionMenu,
  args: { label: "Aksi untuk 7A", items },
  decorators: [
    (Story) => (
      <div className="flex min-h-64 items-center justify-center">
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof RowActionMenu>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Closed: Story = {};
export const OpenDownward: Story = { args: { defaultOpen: true } };
export const OpenUpward: Story = { args: { defaultOpen: true, openUpward: true } };
export const WithDangerItem: Story = {
  args: {
    defaultOpen: true,
    items: [...items, { label: "Hapus", icon: Trash2, onSelect: () => undefined, danger: true }],
  },
};
