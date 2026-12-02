import { screen } from "@testing-library/react";

import { renderWithRouter } from "@/test/render";
import { NOT_TAKEN_MESSAGE, NO_KEY_NOTE, ResultCard, WAITING_RESULT_MESSAGE } from "./ResultCard";
import {
  IN_PROGRESS_DETAIL,
  NOT_TAKEN_DETAIL,
  SCORED_DETAIL,
  WAITING_DETAIL,
} from "./history-fixtures";

describe("ResultCard", () => {
  it("shows score, correct count and times when available", async () => {
    renderWithRouter(<ResultCard detail={SCORED_DETAIL} />);
    expect(await screen.findByLabelText("Nilai")).toHaveTextContent("80");
    expect(screen.getByText("dari 100")).toBeInTheDocument();
    expect(screen.getByText("8 dari 10 soal benar")).toBeInTheDocument();
    expect(screen.getByRole("img", { name: "8 dari 10 jawaban benar" })).toBeInTheDocument();
    expect(screen.getByText("Waktu mulai")).toBeInTheDocument();
    expect(screen.getByText("Waktu kirim")).toBeInTheDocument();
    expect(screen.getByText("Nilai tersedia")).toBeInTheDocument();
    expect(screen.getByText(NO_KEY_NOTE)).toBeInTheDocument();
  });

  it("hides every score field while waiting for the result", async () => {
    renderWithRouter(<ResultCard detail={WAITING_DETAIL} />);
    expect(await screen.findByRole("status")).toHaveTextContent(WAITING_RESULT_MESSAGE);
    expect(screen.queryByLabelText("Nilai")).not.toBeInTheDocument();
    expect(screen.queryByText(/soal benar/)).not.toBeInTheDocument();
    expect(screen.queryByRole("link", { name: /Lanjutkan/ })).not.toBeInTheDocument();
  });

  it("offers to resume a running attempt", async () => {
    renderWithRouter(<ResultCard detail={IN_PROGRESS_DETAIL} />);
    expect(await screen.findByRole("link", { name: /Lanjutkan/ })).toHaveAttribute(
      "href",
      `/siswa/ujian/${IN_PROGRESS_DETAIL.code}`,
    );
  });

  it("explains a missed exam", async () => {
    renderWithRouter(<ResultCard detail={NOT_TAKEN_DETAIL} />);
    expect(await screen.findByRole("status")).toHaveTextContent(NOT_TAKEN_MESSAGE);
    expect(screen.getByText("Tidak mengerjakan")).toBeInTheDocument();
  });
});
