import type { Meta, StoryObj } from "@storybook/react-vite";

import type { TeacherQuestion } from "@/api/client";
import { NEW_QUESTION, QuestionList, QuestionNumberGrid } from "./question-list";

const IMG =
  "data:image/svg+xml;utf8," +
  encodeURIComponent(
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><polygon points="4,60 60,60 4,4" fill="%231f5c4a"/></svg>',
  );

const q = (n: number, body: string, image = false): TeacherQuestion => ({
  id: `q${n}`,
  position: n,
  body,
  image_key: image ? "questions/abc/full.webp" : null,
  image_url: image ? IMG : null,
  thumb_url: image ? IMG : null,
  options: [
    { id: `q${n}a`, position: 1, body: "5/4", is_correct: true },
    { id: `q${n}b`, position: 2, body: "4/6", is_correct: false },
    { id: `q${n}c`, position: 3, body: "1", is_correct: false },
  ],
});

const items = [
  q(1, "Hasil dari 3/4 + 1/2 adalah …"),
  q(2, "Perhatikan gambar segitiga siku-siku berikut. Panjang sisi miringnya adalah …", true),
  q(3, "Bilangan prima antara 10 dan 20 ada sebanyak …"),
];

const meta = {
  title: "UI/QuestionList",
  component: QuestionList,
  args: {
    items,
    selectedId: "q2",
    onSelect: () => undefined,
    onAdd: () => undefined,
    onReorder: () => undefined,
  },
  decorators: [
    (Story) => (
      <div className="max-w-72">
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof QuestionList>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};
export const Locked: Story = { args: { locked: true } };
export const Busy: Story = { args: { busy: true } };
export const Empty: Story = { args: { items: [], selectedId: null } };
export const NewUnsaved: Story = { args: { selectedId: NEW_QUESTION } };
export const AtMaximum: Story = { args: { maxQuestions: 3 } };
export const Highlighted: Story = { args: { highlightId: "q2" } };
export const MissingKey: Story = {
  args: {
    items: [
      items[0]!,
      { ...items[2]!, options: items[2]!.options.map((o) => ({ ...o, is_correct: false })) },
    ],
    highlightId: "q3",
  },
};

export const MobileNumberGrid: StoryObj<typeof QuestionNumberGrid> = {
  render: () => (
    <QuestionNumberGrid
      items={[
        ...items,
        {
          ...items[2]!,
          id: "q4",
          options: items[2]!.options.map((o) => ({ ...o, is_correct: false })),
        },
      ]}
      selectedId="q2"
      onSelect={() => undefined}
      onAdd={() => undefined}
    />
  ),
  globals: { viewport: { value: "mobile1" } },
};
export const MobileNumberGridLocked: StoryObj<typeof QuestionNumberGrid> = {
  render: () => <QuestionNumberGrid items={items} selectedId="q1" locked />,
};
