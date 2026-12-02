import type { Meta, StoryObj } from "@storybook/react-vite";

import { BrandingProvider } from "@/lib/branding/BrandingProvider";
import { neutralBranding } from "@/lib/branding/branding";
import { PreviewExam, PreviewOpening } from "./ExamPreview";
import { storyPreview } from "./story-fixtures";

const meta = {
  title: "Teacher/ExamPreview",
  component: PreviewOpening,
  decorators: [
    (Story) => (
      <BrandingProvider value={{ ...neutralBranding, name: "SMP Nusantara Bandung" }}>
        <Story />
      </BrandingProvider>
    ),
  ],
  args: { room: storyPreview.room, teacherName: "Sari Wulandari", onStart: () => undefined },
} satisfies Meta<typeof PreviewOpening>;

export default meta;
type Story = StoryObj<typeof meta>;

export const HalamanPembukaan: Story = {};
export const TanpaPembukaan: Story = {
  args: { room: { ...storyPreview.room, opening_text: null, target_classes: [] } },
};
export const PengerjaanSoal: StoryObj<typeof PreviewExam> = {
  render: () => <PreviewExam preview={storyPreview} initialIndex={2} />,
};
export const PengerjaanSoalHP: StoryObj<typeof PreviewExam> = {
  render: () => <PreviewExam preview={storyPreview} />,
  globals: { viewport: { value: "mobile1" } },
};
