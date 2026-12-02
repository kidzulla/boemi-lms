import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { ROOM_CODE_HINT, ROOM_CODE_SHAPE_MESSAGE, RoomCodeForm } from "./RoomCodeForm";

describe("RoomCodeForm", () => {
  it("uppercases the code and submits six characters", async () => {
    const onSubmit = vi.fn();
    render(<RoomCodeForm onSubmit={onSubmit} />);
    const input = screen.getByLabelText("Kode Ruang Ujian");
    expect(input).toHaveAccessibleDescription(ROOM_CODE_HINT);
    await userEvent.type(input, "ab7xy2");
    expect(input).toHaveValue("AB7XY2");
    await userEvent.click(screen.getByRole("button", { name: "Masuk" }));
    expect(onSubmit).toHaveBeenCalledWith("AB7XY2");
  });

  it("rejects a malformed code locally", async () => {
    const onSubmit = vi.fn();
    render(<RoomCodeForm onSubmit={onSubmit} variant="sheet" />);
    await userEvent.type(screen.getByLabelText("Kode Ruang Ujian"), "ab7");
    await userEvent.click(screen.getByRole("button", { name: "Masuk" }));
    expect(onSubmit).not.toHaveBeenCalled();
    expect(screen.getByRole("alert")).toHaveTextContent(ROOM_CODE_SHAPE_MESSAGE);
  });

  it("shows the server message in place of the hint and clears it on edit", async () => {
    const onEdit = vi.fn();
    render(
      <RoomCodeForm
        onSubmit={() => undefined}
        defaultCode="k7m4qx"
        error="Room tidak tersedia"
        onEdit={onEdit}
      />,
    );
    const input = screen.getByLabelText("Kode Ruang Ujian");
    expect(input).toHaveValue("K7M4QX");
    expect(input).toHaveAttribute("aria-invalid", "true");
    expect(screen.getByRole("alert")).toHaveTextContent("Room tidak tersedia");
    expect(screen.queryByText(ROOM_CODE_HINT)).not.toBeInTheDocument();
    await userEvent.type(input, "{backspace}");
    expect(onEdit).toHaveBeenCalled();
  });
});
