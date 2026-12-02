import { createFileRoute, useNavigate } from "@tanstack/react-router";

import { SetupWizard } from "@/components/setup/SetupWizard";
import { useSetup } from "@/lib/auth";

export const Route = createFileRoute("/setup")({
  component: SetupRoute,
});

/** Wizard setup awal (ADR-08). Nama produk boleh tampil di sini (DESIGN_SYSTEM 1.4). */
function SetupRoute() {
  const navigate = useNavigate();
  const setup = useSetup();
  return (
    <main className="flex min-h-dvh items-center justify-center p-4">
      <div className="w-full max-w-sm rounded-lg bg-surface p-6 shadow-card">
        <p className="mb-4 text-sm font-medium text-primary-600">Setup awal Boemi LMS</p>
        <SetupWizard
          onSubmit={(body) => setup.mutateAsync(body)}
          onFinished={() => void navigate({ to: "/login", replace: true })}
        />
      </div>
    </main>
  );
}
