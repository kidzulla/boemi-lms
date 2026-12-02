import type { Meta, StoryObj } from "@storybook/react-vite";

import { ActivationProblems } from "./ActivationProblems";

const meta = {
  title: "Teacher/ActivationProblems",
  component: ActivationProblems,
  args: {
    onOpenQuestion: () => undefined,
    onAddQuestion: () => undefined,
    onDismiss: () => undefined,
  },
} satisfies Meta<typeof ActivationProblems>;

export default meta;
type Story = StoryObj<typeof meta>;

export const NoQuestions: Story = {
  args: {
    problems: [
      { question_id: null, position: null, problem: "no_questions", message: "Belum ada soal" },
    ],
  },
};

export const OneProblem: Story = {
  args: {
    problems: [
      {
        question_id: "q3",
        position: 3,
        problem: "no_key",
        message: "Soal 3 belum punya kunci jawaban",
      },
    ],
  },
};

export const ManyProblems: Story = {
  args: {
    problems: [
      {
        question_id: "q2",
        position: 2,
        problem: "no_key",
        message: "Soal 2 belum punya kunci jawaban",
      },
      {
        question_id: "q4",
        position: 4,
        problem: "multiple_keys",
        message: "Soal 4 punya lebih dari satu kunci jawaban",
      },
      {
        question_id: "q5",
        position: 5,
        problem: "too_few_options",
        message: "Soal 5 kurang dari 2 opsi",
      },
    ],
  },
};

export const WithoutDismiss: Story = {
  args: { ...OneProblem.args, onDismiss: undefined },
};
