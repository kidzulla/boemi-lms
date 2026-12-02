import type { Meta, StoryObj } from "@storybook/react-vite";

import { requestSummary } from "@/lib/teacher";

import { AiDraftsReadyCard } from "./AiGenerationStatusCard";
import { params } from "./fixtures";

const meta = {
  title: "Teacher/AI/AiDraftsReadyCard",
  component: AiDraftsReadyCard,
  args: {
    count: 10,
    summary: requestSummary(params),
    expiresText: "29 Nov, 23.01",
    onReview: () => undefined,
    onDiscard: () => undefined,
  },
} satisfies Meta<typeof AiDraftsReadyCard>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Frame 9B dan 8: draf siap, tersimpan sampai 24 jam (K8). */
export const DrafSiap: Story = {};
export const MembuangDraf: Story = { args: { discarding: true } };
