import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { CopyField } from "./copy-field";

describe("CopyField", () => {
  it("copies the value to the clipboard and shows 'Tersalin'", async () => {
    // userEvent memasang stub navigator.clipboard sendiri (jsdom tidak punya).
    const user = userEvent.setup();
    const writeText = vi.spyOn(navigator.clipboard, "writeText");

    render(<CopyField label="Room ID" value="AB7XY2" mono />);
    expect(screen.getByLabelText("Room ID")).toHaveValue("AB7XY2");
    await user.click(screen.getByRole("button", { name: "Salin Room ID" }));
    expect(writeText).toHaveBeenCalledWith("AB7XY2");
    await waitFor(() => expect(screen.getByRole("button", { name: "Tersalin" })).toBeVisible());
    expect(await navigator.clipboard.readText()).toBe("AB7XY2");
  });
});
