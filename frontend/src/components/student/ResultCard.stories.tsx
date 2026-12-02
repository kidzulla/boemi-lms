import type { Meta, StoryObj } from "@storybook/react-vite";

import { RouterStub } from "@/test/router";
import { ResultCard } from "./ResultCard";
import {
  IN_PROGRESS_DETAIL,
  NOT_TAKEN_DETAIL,
  SCORED_DETAIL,
  WAITING_DETAIL,
} from "./history-fixtures";

const meta = {
  title: "Student/ResultCard",
  component: ResultCard,
  args: { detail: SCORED_DETAIL },
  decorators: [
    (Story) => (
      <RouterStub>
        <div className="mx-auto max-w-2xl p-4">
          <Story />
        </div>
      </RouterStub>
    ),
  ],
} satisfies Meta<typeof ResultCard>;

export default meta;
type Story = StoryObj<typeof meta>;

export const NilaiTersedia: Story = {};
export const MenungguHasil: Story = { args: { detail: WAITING_DETAIL } };
export const MasihBerjalan: Story = { args: { detail: IN_PROGRESS_DETAIL } };
export const TidakMengerjakan: Story = { args: { detail: NOT_TAKEN_DETAIL } };
export const ViewportHP: Story = {
  parameters: { viewport: { defaultViewport: "mobile1" } },
};
