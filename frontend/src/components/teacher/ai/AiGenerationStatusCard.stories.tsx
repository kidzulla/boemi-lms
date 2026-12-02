import type { Meta, StoryObj } from "@storybook/react-vite";

import { requestSummary } from "@/lib/teacher";

import { AiGenerationStatusCard } from "./AiGenerationStatusCard";
import { params } from "./fixtures";

const meta = {
  title: "Teacher/AI/AiGenerationStatusCard",
  component: AiGenerationStatusCard,
  args: {
    phase: "relevance_check",
    summary: requestSummary(params),
    topic: params.topic,
    onCancel: () => undefined,
  },
} satisfies Meta<typeof AiGenerationStatusCard>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Frame 3: tahap 1, memeriksa topik. */
export const MemeriksaTopik: Story = {};
/** Frame 9A: tahap 2, membuat soal. */
export const MembuatSoal: Story = { args: { phase: "generating" } };
/** Frame 7F: dilanjutkan dari tab lain atau setelah muat ulang. */
export const DilanjutkanDariTabLain: Story = { args: { phase: "generating", resumed: true } };
export const Membatalkan: Story = { args: { cancelling: true } };
