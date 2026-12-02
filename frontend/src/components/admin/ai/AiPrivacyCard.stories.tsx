import type { Meta, StoryObj } from "@storybook/react-vite";

import { AiPrivacyCard } from "./AiPrivacyCard";

const meta = {
  title: "Admin/AI/AiPrivacyCard",
  component: AiPrivacyCard,
} satisfies Meta<typeof AiPrivacyCard>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Kolom kanan tab Konfigurasi: apa yang dikirim dan tidak pernah dikirim. */
export const Default: Story = {};
