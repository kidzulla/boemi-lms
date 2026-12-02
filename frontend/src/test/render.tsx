import { render } from "@testing-library/react";
import type { ReactNode } from "react";

import { RouterStub } from "./router";

/** `render` di dalam `RouterStub` untuk komponen yang memakai `Link`. */
export function renderWithRouter(ui: ReactNode) {
  return render(<RouterStub>{ui}</RouterStub>);
}
