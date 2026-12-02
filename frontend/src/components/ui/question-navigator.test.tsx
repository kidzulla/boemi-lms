import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { QuestionNavigator, answeredSummary } from "./question-navigator";

describe("QuestionNavigator", () => {
  it("marks answered and current questions and reports selection", async () => {
    const onSelect = vi.fn();
    render(
      <QuestionNavigator total={5} current={1} answered={new Set([0, 3])} onSelect={onSelect} />,
    );
    expect(screen.getByText("2 dari 5 soal sudah dijawab")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Soal 1, sudah dijawab" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Soal 2, belum dijawab" })).toHaveAttribute(
      "aria-current",
      "step",
    );
    expect(screen.getByText("Sedang dibuka")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Soal 4, sudah dijawab" }));
    expect(onSelect).toHaveBeenCalledWith(3);
  });

  it("summarises how many questions are answered", () => {
    expect(answeredSummary(new Set([0, 3, 9]), 5)).toBe("2 dari 5 soal sudah dijawab");
  });
});
