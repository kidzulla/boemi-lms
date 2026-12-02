import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";

import { SAMPLE_COLORS } from "@/lib/branding/sample-colors";
import { BrandColorField } from "./brand-color-field";

function Controlled({ initial, onChange }: { initial: string; onChange?: (hex: string) => void }) {
  const [value, setValue] = useState(initial);
  return (
    <BrandColorField
      value={value}
      onChange={(hex) => {
        setValue(hex);
        onChange?.(hex);
      }}
    />
  );
}

describe("BrandColorField", () => {
  it("selects a preset colour and marks it pressed", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Controlled initial={SAMPLE_COLORS.green} onChange={onChange} />);
    const preset = screen.getByRole("button", { name: `Ungu ${SAMPLE_COLORS.purple}` });
    expect(preset).toHaveAttribute("aria-pressed", "false");
    await user.click(preset);
    expect(onChange).toHaveBeenCalledWith(SAMPLE_COLORS.purple);
    expect(preset).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByLabelText("Kode hex")).toHaveValue(SAMPLE_COLORS.purple);
  });

  it("shows the contrast message for a light colour and never the ratio", () => {
    render(<Controlled initial={SAMPLE_COLORS.lowContrast} />);
    expect(
      screen.getByText("Warna ini terlalu terang/gelap untuk dibaca. Pilih warna lain."),
    ).toBeInTheDocument();
    expect(screen.queryByText(/:1/)).not.toBeInTheDocument();
  });

  it("disables and strikes through swatches below AA contrast", () => {
    render(<Controlled initial={SAMPLE_COLORS.green} />);
    const low = screen.getByRole("button", { name: /^50 #[0-9a-f]{6}, kontras kurang$/ });
    expect(low).toBeDisabled();
    expect(low.querySelector(".line-through")).not.toBeNull();
    const ok = screen.getByRole("button", { name: `600 ${SAMPLE_COLORS.green}` });
    expect(ok).toBeEnabled();
    expect(ok).toHaveAttribute("aria-pressed", "true");
  });

  it("accepts a valid hex typed in and rejects invalid input", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Controlled initial={SAMPLE_COLORS.green} onChange={onChange} />);
    const input = screen.getByLabelText("Kode hex");
    await user.clear(input);
    await user.type(input, SAMPLE_COLORS.invalid);
    expect(screen.getByText("Kode hex tidak valid")).toBeInTheDocument();
    await user.clear(input);
    await user.type(input, SAMPLE_COLORS.red);
    expect(onChange).toHaveBeenLastCalledWith(SAMPLE_COLORS.red);
    expect(screen.queryByText("Kode hex tidak valid")).not.toBeInTheDocument();
  });
});
