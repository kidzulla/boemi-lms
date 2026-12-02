import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { RowActionMenu } from "./row-action-menu";

describe("RowActionMenu", () => {
  it("opens a menu with items and a danger separator, closes on Esc and returns focus", async () => {
    const user = userEvent.setup();
    const onEdit = vi.fn();
    render(
      <RowActionMenu
        label="Aksi untuk 7A"
        items={[
          { label: "Ubah", onSelect: onEdit },
          { label: "Hapus", onSelect: () => undefined, danger: true },
        ]}
      />,
    );
    const trigger = screen.getByRole("button", { name: "Aksi untuk 7A" });
    expect(trigger).toHaveAttribute("aria-haspopup", "menu");
    expect(trigger).toHaveAttribute("aria-expanded", "false");

    await user.click(trigger);
    const menu = await screen.findByRole("menu");
    expect(menu).toBeInTheDocument();
    expect(trigger).toHaveAttribute("aria-expanded", "true");
    expect(screen.getAllByRole("menuitem")).toHaveLength(2);
    expect(screen.getByRole("separator")).toBeInTheDocument();

    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
    expect(trigger).toHaveFocus();
  });

  it("calls onSelect of the clicked item", async () => {
    const user = userEvent.setup();
    const onEdit = vi.fn();
    render(<RowActionMenu label="Aksi untuk 7A" items={[{ label: "Ubah", onSelect: onEdit }]} />);
    await user.click(screen.getByRole("button", { name: "Aksi untuk 7A" }));
    await user.click(await screen.findByRole("menuitem", { name: "Ubah" }));
    expect(onEdit).toHaveBeenCalledTimes(1);
  });
});
