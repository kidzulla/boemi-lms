import type { Meta, StoryObj } from "@storybook/react-vite";

import { AmnestyDialog, RaiseFocusLimitDialog } from "./FocusDialogs";

const noop = () => undefined;

const meta = {
  title: "Teacher/FocusDialogs",
  parameters: { layout: "fullscreen" },
} satisfies Meta;

export default meta;
type Story = StoryObj<typeof meta>;

export const NaikkanBatas: Story = {
  render: () => <RaiseFocusLimitDialog open onOpenChange={noop} current={3} onConfirm={noop} />,
};
export const NaikkanBatasMemproses: Story = {
  render: () => (
    <RaiseFocusLimitDialog open onOpenChange={noop} current={3} processing onConfirm={noop} />
  ),
};
export const NaikkanBatasSudahMaksimum: Story = {
  render: () => <RaiseFocusLimitDialog open onOpenChange={noop} current={10} onConfirm={noop} />,
};

export const AmnestiMasihMengerjakan: Story = {
  render: () => (
    <AmnestyDialog
      open
      onOpenChange={noop}
      row={{ full_name: "Aisyah Putri", status: "in_progress", active_violation_count: 3 }}
      limit={4}
      roomCode="K7M4QX"
      remaining="32:10"
      onConfirm={noop}
    />
  ),
};
export const AmnestiBukaKembali: Story = {
  render: () => (
    <AmnestyDialog
      open
      onOpenChange={noop}
      row={{ full_name: "Bima Saputra", status: "submitted", active_violation_count: 4 }}
      limit={4}
      roomCode="K7M4QX"
      remaining="31:05"
      onConfirm={noop}
    />
  ),
};
export const AmnestiMemproses: Story = {
  render: () => (
    <AmnestyDialog
      open
      onOpenChange={noop}
      row={{ full_name: "Bima Saputra", status: "submitted", active_violation_count: 4 }}
      limit={4}
      roomCode="K7M4QX"
      remaining="31:05"
      processing
      onConfirm={noop}
    />
  ),
};
