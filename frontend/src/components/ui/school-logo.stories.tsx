import type { Meta, StoryObj } from "@storybook/react-vite";

import { SchoolLogo } from "./school-logo";

const LOGO =
  "data:image/svg+xml;utf8," +
  encodeURIComponent(
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><circle cx="32" cy="32" r="30" fill="%231f5c4a"/><text x="32" y="40" font-size="24" text-anchor="middle" fill="white" font-family="sans-serif">N</text></svg>',
  );

const meta = {
  title: "UI/SchoolLogo",
  component: SchoolLogo,
  args: { name: "SMP Nusantara 1", size: "lg" },
} satisfies Meta<typeof SchoolLogo>;

export default meta;
type Story = StoryObj<typeof meta>;

export const WithLogo: Story = { args: { logoUrl: LOGO } };
export const FallbackInitials: Story = {};
export const LoadingSkeleton: Story = { args: { loading: true } };
export const Sizes: Story = {
  render: (args) => (
    <div className="flex items-end gap-3">
      <SchoolLogo {...args} size="sm" />
      <SchoolLogo {...args} size="md" />
      <SchoolLogo {...args} size="lg" />
    </div>
  ),
};
