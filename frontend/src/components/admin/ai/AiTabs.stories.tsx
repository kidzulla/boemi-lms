import type { Meta, StoryObj } from "@storybook/react-vite";

import { RouterStub } from "@/test/router";
import { AiTabs } from "./AiTabs";

const meta = {
  title: "Admin/AI/AiTabs",
  component: AiTabs,
  decorators: [
    (Story) => (
      <RouterStub>
        <Story />
      </RouterStub>
    ),
  ],
  args: { current: "konfigurasi" },
} satisfies Meta<typeof AiTabs>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Konfigurasi: Story = {};
export const Pemakaian: Story = { args: { current: "pemakaian" } };
