import type { Meta, StoryObj } from "@storybook/react-vite";

import { ApiError } from "@/api/client";
import { SetupWizard } from "./SetupWizard";

const meta = {
  title: "Setup/SetupWizard",
  component: SetupWizard,
  args: {
    onSubmit: async () => undefined,
    onFinished: () => undefined,
  },
  decorators: [
    (Story) => (
      <div className="mx-auto w-full max-w-sm rounded-lg bg-surface p-6 shadow-card">
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof SetupWizard>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Step1Token: Story = {};
export const Step2SchoolName: Story = { args: { initialStep: 2 } };
export const Step3SuperAdmin: Story = { args: { initialStep: 3 } };
export const TokenInvalid: Story = {
  args: { initialError: "Kode setup tidak cocok. Lihat output install.sh di server." },
};
/** Isi langkah 3 dan tekan "Selesaikan setup": server menolak kode setup. */
export const RejectedOnSubmit: Story = {
  args: {
    initialStep: 3,
    onSubmit: async () => {
      throw new ApiError(403, {
        code: "SETUP_TOKEN_INVALID",
        message: "Kode setup tidak cocok. Lihat output install.sh di server.",
      });
    },
  },
};
export const Done: Story = { args: { initialStep: "done" } };
