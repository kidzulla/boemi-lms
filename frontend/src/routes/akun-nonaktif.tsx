import { createFileRoute } from "@tanstack/react-router";

import { InactiveAccountPage } from "@/components/InactiveAccountPage";

export const Route = createFileRoute("/akun-nonaktif")({
  component: InactiveAccountPage,
});
