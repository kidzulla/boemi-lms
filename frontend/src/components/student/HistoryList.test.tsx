import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { renderWithRouter } from "@/test/render";
import { FILTERED_EMPTY_MESSAGE, HistoryList } from "./HistoryList";
import { WAITING_RESULT_MESSAGE } from "./WaitingResultDialog";
import { IN_PROGRESS_ITEM, NOT_TAKEN_ITEM, SCORED_ITEM, WAITING_ITEM } from "./history-fixtures";

describe("HistoryList", () => {
  it("shows the score only when it is available", async () => {
    renderWithRouter(<HistoryList items={[SCORED_ITEM, WAITING_ITEM, NOT_TAKEN_ITEM]} />);
    const rows = await screen.findAllByRole("listitem");
    expect(rows).toHaveLength(3);

    const scored = within(rows[0]!);
    expect(scored.getByText("Nilai tersedia")).toBeInTheDocument();
    expect(scored.getByLabelText("Nilai")).toHaveTextContent("80");
    expect(scored.getByRole("link")).toHaveAttribute(
      "href",
      `/siswa/riwayat/${SCORED_ITEM.room_id}`,
    );
    expect(scored.getByText(/^Matematika · Budi Santoso · 17 Nov 2026$/)).toBeInTheDocument();

    const waiting = within(rows[1]!);
    expect(waiting.getByText("Menunggu hasil")).toBeInTheDocument();
    expect(waiting.getByLabelText("Nilai belum tersedia")).toHaveTextContent("–");
    expect(waiting.queryByLabelText("Nilai")).not.toBeInTheDocument();
    expect(waiting.queryByRole("link")).not.toBeInTheDocument();

    const notTaken = within(rows[2]!);
    expect(notTaken.getByText("Tidak mengerjakan")).toBeInTheDocument();
    expect(notTaken.getByText(/· –$/)).toBeInTheDocument();
    expect(notTaken.getByLabelText("Nilai belum ada")).toHaveTextContent("–");
    expect(notTaken.queryByRole("link")).not.toBeInTheDocument();
    expect(notTaken.queryByRole("button")).not.toBeInTheDocument();
  });

  it("opens the waiting dialog without any score", async () => {
    renderWithRouter(<HistoryList items={[WAITING_ITEM]} />);
    await userEvent.click(await screen.findByRole("button", { name: /Penilaian Tengah Semester/ }));
    const dialog = screen.getByRole("dialog", { name: WAITING_ITEM.title });
    expect(within(dialog).getByText(WAITING_RESULT_MESSAGE)).toBeInTheDocument();
    expect(within(dialog).queryByRole("link", { name: "Lanjutkan" })).not.toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole("button", { name: "Tutup" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("offers to resume an attempt that is still running", async () => {
    renderWithRouter(<HistoryList items={[IN_PROGRESS_ITEM]} />);
    await userEvent.click(await screen.findByRole("button", { name: /Kuis Pecahan/ }));
    expect(screen.getByRole("link", { name: "Lanjutkan" })).toHaveAttribute(
      "href",
      `/siswa/ujian/${IN_PROGRESS_ITEM.code}`,
    );
  });

  it("renders a table on desktop", async () => {
    renderWithRouter(<HistoryList items={[SCORED_ITEM, NOT_TAKEN_ITEM]} layout="table" />);
    const table = await screen.findByRole("table", { name: "Riwayat Ujian" });
    expect(within(table).getByRole("columnheader", { name: "Tanggal dikerjakan" })).toBeVisible();
    expect(within(table).getAllByRole("row")).toHaveLength(3);
    expect(within(table).getByLabelText("Nilai")).toHaveTextContent("80");
  });

  it("renders the filtered-empty and loading states", async () => {
    const { unmount } = renderWithRouter(<HistoryList items={[]} />);
    expect(await screen.findByText(FILTERED_EMPTY_MESSAGE)).toBeInTheDocument();
    unmount();
    renderWithRouter(<HistoryList items={[]} loading />);
    expect(await screen.findByText("Memuat riwayat…")).toHaveAttribute("aria-busy", "true");
  });
});
