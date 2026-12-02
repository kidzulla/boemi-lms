import type { Meta, StoryObj } from "@storybook/react-vite";

import { Button } from "./button";
import { ExamLockedScreen } from "./exam-locked-screen";

const meta = {
  title: "UI/ExamLockedScreen",
  component: ExamLockedScreen,
  parameters: { layout: "fullscreen" },
} satisfies Meta<typeof ExamLockedScreen>;

export default meta;
type Story = StoryObj<typeof meta>;

export const SesiDiambilAlih: Story = {};
export const DenganNamaUjianDanAksi: Story = {
  args: {
    meta: (
      <>
        Penilaian Tengah Semester IPA · Room ID <span className="font-mono">K7M4QX</span>
      </>
    ),
    action: (
      <>
        <Button type="button" variant="secondary" size="lg">
          Kembali ke beranda
        </Button>
        <Button type="button" variant="ghost" size="lg">
          Lanjutkan di sini
        </Button>
      </>
    ),
  },
};
