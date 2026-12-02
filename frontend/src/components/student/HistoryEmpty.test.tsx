import { render, screen } from "@testing-library/react";

import { EMPTY_HISTORY_DESCRIPTION, EMPTY_HISTORY_TITLE, HistoryEmpty } from "./HistoryEmpty";

describe("HistoryEmpty", () => {
  it("uses the standard copy and names the phone entry button", () => {
    render(<HistoryEmpty />);
    expect(screen.getByRole("heading", { name: EMPTY_HISTORY_TITLE })).toBeInTheDocument();
    expect(screen.getByText(EMPTY_HISTORY_DESCRIPTION)).toBeInTheDocument();
    expect(screen.getAllByRole("listitem")).toHaveLength(3);
    expect(screen.getByText(/Tekan Masuk ruang ujian/)).toBeInTheDocument();
  });

  it("points to the code field on desktop", () => {
    render(<HistoryEmpty layout="desktop" />);
    expect(screen.getByText(/kolom Kode Ruang Ujian/)).toBeInTheDocument();
  });
});
