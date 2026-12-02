import { Link } from "@tanstack/react-router";
import { ArrowRight, Eye } from "lucide-react";

import { Button } from "@/components/ui/button";

/**
 * Banner di Daftar Room (S12, FR-63, desain G1): ajakan masuk mode pengawas
 * untuk guru yang bertugas mengawasi ujian guru lain.
 */
export function MonitorModeBanner() {
  return (
    <section
      aria-label="Mode pengawas"
      className="flex flex-col gap-3 rounded-md border border-primary-100 bg-primary-50 p-3 text-sm text-primary-700 sm:flex-row sm:items-center"
    >
      <div className="flex min-w-0 flex-1 items-start gap-2">
        <Eye className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
        <div className="flex min-w-0 flex-col gap-0.5">
          <p className="font-medium">Bertugas mengawasi ujian?</p>
          <p className="text-text">
            Pantau siswa dari room guru lain lewat Room ID, tanpa akun tambahan.
          </p>
        </div>
      </div>
      <Button asChild variant="secondary" className="shrink-0 sm:ml-auto">
        <Link to="/guru/pengawas">
          Masuk mode pengawas
          <ArrowRight aria-hidden="true" />
        </Link>
      </Button>
    </section>
  );
}
