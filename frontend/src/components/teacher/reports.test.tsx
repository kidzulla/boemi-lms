import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { ProgressTable } from "./ProgressTable";
import { progressRows, resultRows, resultsSummary } from "./report-fixtures";
import { ResultsSummary } from "./ResultsSummary";
import { ResultsTable } from "./ResultsTable";

/** Baris tabel desktop (kartu HP dirender juga, tapi bukan `row`). */
const bodyRows = () => within(screen.getByRole("table")).getAllByRole("row").slice(1);

describe("ProgressTable", () => {
  it("lists students still working first with a live remaining time", () => {
    render(<ProgressTable rows={progressRows} roomStatus="active" elapsedMs={4_000} />);
    const first = bodyRows()[0];
    expect(first).toHaveTextContent("Budi Santoso");
    expect(first).toHaveTextContent("Sedang mengerjakan");
    expect(first).toHaveTextContent("Sisa 12:30");
    expect(first).toHaveTextContent("Tutup halaman ×2");
    expect(
      within(screen.getByRole("table")).getByText(/di luar kelas sasaran/),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Semua (4)" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
  });

  it("filters by status with counts", async () => {
    const user = userEvent.setup();
    render(<ProgressTable rows={progressRows} roomStatus="active" />);
    await user.click(screen.getByRole("button", { name: /^Sudah mengirim/ }));
    expect(bodyRows().every((r) => r.textContent?.includes("Sudah mengirim"))).toBe(true);
  });

  it("does not flag outsiders when the room has no target class", () => {
    render(<ProgressTable rows={progressRows} roomStatus="active" hasTargets={false} />);
    expect(screen.queryByText(/di luar kelas sasaran/)).not.toBeInTheDocument();
  });

  it("shows not started as not taken on a closed room", () => {
    render(<ProgressTable rows={progressRows.slice(0, 1)} roomStatus="closed" />);
    expect(bodyRows()[0]).toHaveTextContent("Tidak mengerjakan");
  });
});

describe("ResultsTable", () => {
  it("sorts by score, highest first, then toggles", async () => {
    const user = userEvent.setup();
    render(<ResultsTable rows={resultRows} roomStatus="closed" questionCount={10} />);
    expect(bodyRows()[0]).toHaveTextContent("Cici Rahma");
    expect(within(bodyRows()[0]!).getByText("9 dari 10")).toBeInTheDocument();
    expect(bodyRows()[1]).toHaveTextContent("Waktu habis");
    await user.click(screen.getByRole("button", { name: "Nilai tertinggi dulu" }));
    expect(screen.getByRole("button", { name: "Nilai terendah dulu" })).toBeInTheDocument();
    expect(bodyRows()[0]).toHaveTextContent("Dodi Pratama");
    expect(bodyRows()[3]).toHaveTextContent("–");
  });

  it("filters students who did not take the exam", async () => {
    const user = userEvent.setup();
    render(<ResultsTable rows={resultRows} roomStatus="closed" questionCount={10} />);
    await user.click(screen.getByRole("button", { name: /^Tidak mengerjakan/ }));
    expect(bodyRows()).toHaveLength(2);
    expect(bodyRows().some((r) => r.textContent?.includes("Sudah mengirim"))).toBe(false);
    expect(bodyRows()[0]).toHaveTextContent("Tidak mengerjakan");
  });

  it("shows only submitted students as provisional scores while active", () => {
    render(<ResultsTable rows={resultRows} roomStatus="active" questionCount={10} />);
    expect(screen.queryByRole("button", { name: /^Tidak mengerjakan/ })).not.toBeInTheDocument();
    expect(bodyRows().length).toBe(resultRows.filter((r) => r.status === "submitted").length);
  });
});

describe("ResultsSummary", () => {
  it("shows average, participation, highest and lowest", () => {
    render(<ResultsSummary summary={{ ...resultsSummary, average_score: 78.5 }} />);
    expect(screen.getByText("78,5")).toBeInTheDocument();
    expect(screen.getByText("dari 4")).toBeInTheDocument();
    expect(screen.getByText("90")).toBeInTheDocument();
    expect(screen.getByText("60")).toBeInTheDocument();
  });
});
