import type { Meta, StoryObj } from "@storybook/react-vite";

import { RouterStub } from "@/test/router";
import { HistoryList } from "./HistoryList";
import { HISTORY_ITEMS, NOT_TAKEN_ITEM, SCORED_ITEM, WAITING_ITEM } from "./history-fixtures";

const meta = {
  title: "Student/HistoryList",
  component: HistoryList,
  args: { items: HISTORY_ITEMS, layout: "list" },
  decorators: [
    (Story) => (
      <RouterStub>
        <div className="mx-auto max-w-5xl bg-surface-muted p-4">
          <Story />
        </div>
      </RouterStub>
    ),
  ],
} satisfies Meta<typeof HistoryList>;

export default meta;
type Story = StoryObj<typeof meta>;

export const SemuaStatusHP: Story = {};
export const SemuaStatusDesktop: Story = { args: { layout: "table" } };
export const NilaiTersedia: Story = { args: { items: [SCORED_ITEM] } };
export const MenungguHasil: Story = { args: { items: [WAITING_ITEM] } };
export const TidakMengerjakan: Story = { args: { items: [NOT_TAKEN_ITEM] } };
export const KosongSetelahFilter: Story = { args: { items: [] } };
export const Memuat: Story = { args: { items: [], loading: true } };
