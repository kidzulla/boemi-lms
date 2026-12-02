import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import type { RoomProblem } from "@/api/client";
import { ActivationProblems } from "./ActivationProblems";

const problems: RoomProblem[] = [
  {
    question_id: "q2",
    position: 2,
    problem: "no_key",
    message: "Soal 2 belum punya kunci jawaban",
  },
  {
    question_id: "q5",
    position: 5,
    problem: "too_few_options",
    message: "Soal 5 kurang dari 2 opsi",
  },
];

describe("ActivationProblems", () => {
  it("lists every problem and opens the question on click", async () => {
    const user = userEvent.setup();
    const onOpenQuestion = vi.fn();
    render(<ActivationProblems problems={problems} onOpenQuestion={onOpenQuestion} />);
    expect(screen.getByRole("alert")).toHaveTextContent("Room belum bisa diaktifkan");
    expect(screen.getAllByRole("listitem")).toHaveLength(2);
    await user.click(screen.getByRole("button", { name: "Soal 5 kurang dari 2 opsi" }));
    expect(onOpenQuestion).toHaveBeenCalledWith(problems[1]);
  });

  it("offers to add a question when the room is empty", async () => {
    const user = userEvent.setup();
    const onAddQuestion = vi.fn();
    render(
      <ActivationProblems
        problems={[
          { question_id: null, position: null, problem: "no_questions", message: "Belum ada soal" },
        ]}
        onAddQuestion={onAddQuestion}
      />,
    );
    await user.click(screen.getByRole("button", { name: "Tambah soal" }));
    expect(onAddQuestion).toHaveBeenCalled();
    expect(screen.queryByRole("list")).not.toBeInTheDocument();
  });

  it("renders nothing without problems", () => {
    const { container } = render(<ActivationProblems problems={[]} />);
    expect(container).toBeEmptyDOMElement();
  });
});
