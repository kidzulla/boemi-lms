import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { AiStatusCard } from "./AiStatusCard";
import { AiUsagePanel } from "./AiUsagePanel";
import {
  activeConfig,
  emptyUsage,
  filledUsage,
  inactiveConfig,
  noPriceUsage,
  notConfigured,
} from "./fixtures";

describe("AiUsagePanel", () => {
  it("shows totals and one row per teacher in server order", () => {
    render(<AiUsagePanel period="30d" onPeriodChange={() => undefined} usage={filledUsage} />);
    expect(screen.getByText("30 Okt 2026 sampai 28 Nov 2026")).toBeInTheDocument();
    expect(screen.getByText("3 gagal · 2 diblokir relevansi")).toBeInTheDocument();
    expect(screen.getByText("dari 3 guru")).toBeInTheDocument();
    expect(screen.getByText("96.500 / 214.300")).toBeInTheDocument();
    expect(screen.getByText("US$2,34")).toBeInTheDocument();

    const rows = screen.getAllByRole("row").slice(1);
    expect(rows).toHaveLength(3);
    expect(within(rows[0]).getByText("Guru Contoh Satu")).toBeInTheDocument();
    expect(within(rows[0]).getByText("US$1,20")).toBeInTheDocument();
    expect(within(rows[1]).getByText("US$1,14")).toBeInTheDocument();
    // No price for this teacher's model: a dash, tokens still shown.
    expect(within(rows[2]).getByText("–")).toBeInTheDocument();
    expect(within(rows[2]).getByText("18.000 / 34.000")).toBeInTheDocument();
  });

  it("shows tokens only when no price is known for the model in use", () => {
    render(<AiUsagePanel period="30d" onPeriodChange={() => undefined} usage={noPriceUsage} />);
    expect(
      screen.getByText(
        "Tidak ada informasi harga untuk model yang dipakai, jadi hanya jumlah token yang ditampilkan.",
      ),
    ).toBeInTheDocument();
    expect(screen.queryByText("Perkiraan biaya")).not.toBeInTheDocument();
    expect(screen.queryByRole("columnheader", { name: "Perkiraan biaya" })).not.toBeInTheDocument();
    expect(screen.getByText("96.500 / 214.300")).toBeInTheDocument();
    const rows = screen.getAllByRole("row").slice(1);
    expect(within(rows[2]).getByText("18.000 / 34.000")).toBeInTheDocument();
    expect(within(rows[2]).queryByText("–")).not.toBeInTheDocument();
  });

  it("explains an empty period instead of showing an empty table", () => {
    render(<AiUsagePanel period="today" onPeriodChange={() => undefined} usage={emptyUsage} />);
    expect(screen.getByText("Belum ada pemakaian pada periode ini")).toBeInTheDocument();
    expect(screen.queryByRole("table")).not.toBeInTheDocument();
  });

  it("reports the chosen period", async () => {
    const user = userEvent.setup();
    const onPeriodChange = vi.fn();
    render(<AiUsagePanel period="30d" onPeriodChange={onPeriodChange} usage={filledUsage} />);
    expect(screen.getByRole("button", { name: "30 hari" })).toHaveAttribute("aria-pressed", "true");
    await user.click(screen.getByRole("button", { name: "Bulan ini" }));
    expect(onPeriodChange).toHaveBeenCalledWith("month");
  });

  it("warns at 80% of the monthly token limit and announces when it is reached", () => {
    const { rerender } = render(
      <AiUsagePanel
        period="month"
        onPeriodChange={() => undefined}
        usage={{ ...filledUsage, monthly_level: "warning", monthly_percent: 83 }}
      />,
    );
    expect(
      screen.getByText("Pemakaian bulan ini sudah 83% dari batas token sekolah."),
    ).toBeInTheDocument();
    rerender(
      <AiUsagePanel
        period="month"
        onPeriodChange={() => undefined}
        usage={{ ...filledUsage, monthly_level: "reached", monthly_percent: 104 }}
      />,
    );
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Batas pemakaian AI sekolah bulan ini sudah tercapai.",
    );
  });

  it("says so when usage cannot be loaded", () => {
    render(<AiUsagePanel period="30d" onPeriodChange={() => undefined} usage={undefined} failed />);
    expect(screen.getByText(/Data pemakaian tidak bisa dimuat/)).toBeInTheDocument();
  });
});

describe("AiStatusCard", () => {
  it("offers no switch before a configuration exists", () => {
    render(<AiStatusCard config={notConfigured} onEnable={vi.fn()} onDisable={vi.fn()} />);
    expect(screen.getByText("Belum dikonfigurasi")).toBeInTheDocument();
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });

  it("disables only after confirmation", async () => {
    const user = userEvent.setup();
    const onDisable = vi.fn();
    render(<AiStatusCard config={activeConfig} onEnable={vi.fn()} onDisable={onDisable} />);
    await user.click(screen.getByRole("button", { name: "Nonaktifkan" }));
    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).getByText("Nonaktifkan Asisten AI?")).toBeInTheDocument();
    expect(onDisable).not.toHaveBeenCalled();
    await user.click(within(dialog).getByRole("button", { name: "Nonaktifkan" }));
    expect(onDisable).toHaveBeenCalledTimes(1);
  });

  it("re-enables in one step", async () => {
    const user = userEvent.setup();
    const onEnable = vi.fn();
    render(<AiStatusCard config={inactiveConfig} onEnable={onEnable} onDisable={vi.fn()} />);
    expect(screen.getByText("Nonaktif")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Aktifkan lagi" }));
    expect(onEnable).toHaveBeenCalledTimes(1);
  });
});
