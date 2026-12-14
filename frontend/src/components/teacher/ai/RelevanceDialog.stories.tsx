import type { Meta, StoryObj } from "@storybook/react-vite";

import { RelevanceDialog } from "./RelevanceDialog";
import { params } from "./fixtures";

const meta = {
  title: "Teacher/AI/RelevanceDialog",
  component: RelevanceDialog,
  args: {
    open: true,
    subject: "Matematika",
    grade: 8,
    reason: "Metode grafik biasanya dibahas di kelas 9.",
    topic: params.topic,
    suggestions: ["SPLDV metode substitusi", "SPLDV metode eliminasi"],
    onContinue: () => undefined,
    onEditTopic: () => undefined,
    onPickSuggestion: () => undefined,
  },
} satisfies Meta<typeof RelevanceDialog>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Frame 4: Sebagian relevan, wajib dijawab. */
export const SebagianRelevan: Story = {};
export const TanpaSaran: Story = { args: { suggestions: [] } };
export const MemprosesLanjut: Story = { args: { processing: "continue" } };
export const MemprosesUbahTopik: Story = { args: { processing: "edit" } };
