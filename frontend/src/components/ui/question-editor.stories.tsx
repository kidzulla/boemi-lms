import type { Meta, StoryObj } from "@storybook/react-vite";

import type { TeacherQuestion } from "@/api/client";
import { QuestionEditor } from "./question-editor";

const IMG =
  "data:image/svg+xml;utf8," +
  encodeURIComponent(
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><polygon points="4,60 60,60 4,4" fill="%231f5c4a"/></svg>',
  );

const existing: TeacherQuestion = {
  id: "q2",
  position: 2,
  body: "Perhatikan gambar segitiga siku-siku berikut. Panjang sisi miringnya adalah …",
  image_key: "questions/abc/full.webp",
  image_url: IMG,
  thumb_url: IMG,
  options: [
    { id: "a", position: 1, body: "5 cm", is_correct: true },
    { id: "b", position: 2, body: "6 cm", is_correct: false },
    { id: "c", position: 3, body: "7 cm", is_correct: false },
    { id: "d", position: 4, body: "12 cm", is_correct: false },
  ],
};

const fakeUpload = async (file: File) => ({
  image_key: "questions/new/full.webp",
  url: IMG,
  thumb_url: IMG,
  width: 640,
  height: 480,
  bytes: file.size,
  expires_at: new Date().toISOString(),
});

const meta = {
  title: "UI/QuestionEditor",
  component: QuestionEditor,
  args: {
    onSubmit: () => undefined,
    upload: fakeUpload,
    maxOptions: 5,
    number: 2,
    total: 10,
    onDelete: () => undefined,
    onPrev: () => undefined,
    onNext: () => undefined,
    onMoveUp: () => undefined,
    onMoveDown: () => undefined,
  },
} satisfies Meta<typeof QuestionEditor>;

export default meta;
type Story = StoryObj<typeof meta>;

export const NewQuestion: Story = { args: { number: 11, total: 11, onNext: undefined } };
export const FirstQuestionNoPrev: Story = {
  args: { value: existing, number: 1, onPrev: undefined, onMoveUp: undefined },
};
export const Editing: Story = { args: { value: existing } };
export const MaxOptions: Story = {
  args: {
    value: {
      ...existing,
      options: [...existing.options, { id: "e", position: 5, body: "13 cm", is_correct: false }],
    },
  },
};
export const ServerErrors: Story = {
  args: {
    value: existing,
    serverErrors: {
      "options[1].body": "Opsi harus berisi teks atau gambar",
      options: "Tandai tepat satu kunci jawaban",
    },
  },
};
export const Submitting: Story = { args: { value: existing, submitting: true } };
export const Locked: Story = { args: { value: existing, locked: true } };
export const UploadDisabled: Story = { args: { value: existing, upload: undefined } };
