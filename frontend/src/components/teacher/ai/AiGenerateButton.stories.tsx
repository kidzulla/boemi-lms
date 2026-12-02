import type { Meta, StoryObj } from "@storybook/react-vite";

import { aiButtonHint } from "@/lib/teacher";

import { AiGenerateButton } from "./AiGenerateButton";
import { aiStatus } from "./fixtures";

const meta = {
  title: "Teacher/AI/AiGenerateButton",
  component: AiGenerateButton,
  args: { state: "on", hint: aiButtonHint("on", aiStatus, 100), onClick: () => undefined },
} satisfies Meta<typeof AiGenerateButton>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Frame 1A: aktif dengan sisa jatah. */
export const Aktif: Story = {};
/** Frame 1B: jatah hari ini habis, dengan jam pulih. */
export const JatahHabis: Story = {
  args: { state: "quota", hint: aiButtonHint("quota", aiStatus, 100) },
};
/** Frame 1C: room penuh; angka dari `max_questions` server. */
export const RoomPenuh: Story = {
  args: { state: "full", hint: aiButtonHint("full", aiStatus, 100) },
};
export const BatasBulanan: Story = {
  args: { state: "monthly", hint: aiButtonHint("monthly", aiStatus, 100) },
};
/** Frame 3: terkunci selama soal dibuat. */
export const Menunggu: Story = {
  args: { state: "pending", hint: aiButtonHint("pending", aiStatus, 100) },
};
/** Frame 9B: draf menunggu ditinjau. */
export const DrafBelumDitinjau: Story = {
  args: { state: "review", hint: aiButtonHint("review", aiStatus, 100) },
};
/** Frame 1D: fitur tidak Aktif atau room bukan Draf, tombol tidak dirender. */
export const TidakTampil: Story = { args: { state: "hidden", hint: "" } };
