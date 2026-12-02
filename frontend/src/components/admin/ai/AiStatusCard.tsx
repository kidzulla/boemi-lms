import { useState } from "react";

import type { AiConfigResponse } from "@/api/client";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { StatusBadge } from "@/components/ui/status-badge";
import { STATUS_BADGE, STATUS_TITLE_ID, statusDescription } from "@/lib/admin/ai";

export interface AiStatusCardProps {
  config: AiConfigResponse;
  onEnable: () => void;
  onDisable: () => void;
  /** Aktif/nonaktif sedang diproses. */
  busy?: boolean;
}

/**
 * Kartu Status fitur (FR-83, FR-86, docs/DESIGN_SYSTEM.md 5.4): badge, apa
 * artinya bagi guru, dan Nonaktifkan / Aktifkan lagi. Tampil di kedua tab.
 */
export function AiStatusCard({ config, onEnable, onDisable, busy = false }: AiStatusCardProps) {
  const [confirming, setConfirming] = useState(false);
  const configured = config.status !== "not_configured";

  return (
    <section
      aria-labelledby={STATUS_TITLE_ID}
      className="flex flex-col gap-3 rounded-lg bg-surface p-4 shadow-card sm:flex-row sm:items-center sm:justify-between sm:p-6"
    >
      <div className="flex min-w-0 flex-col gap-1">
        <div className="flex flex-wrap items-center gap-2">
          <h2
            id={STATUS_TITLE_ID}
            tabIndex={-1}
            className="text-lg font-semibold text-text focus:outline-none"
          >
            Status fitur
          </h2>
          <StatusBadge kind={STATUS_BADGE[config.status]} />
        </div>
        <p className="text-sm text-text-muted">{statusDescription(config)}</p>
      </div>
      {configured ? (
        config.enabled ? (
          <Button
            variant="secondary"
            className="shrink-0"
            disabled={busy}
            onClick={() => setConfirming(true)}
          >
            Nonaktifkan
          </Button>
        ) : (
          <Button className="shrink-0" loading={busy} onClick={onEnable}>
            Aktifkan lagi
          </Button>
        )
      ) : null}

      <ConfirmDialog
        open={confirming}
        onOpenChange={setConfirming}
        title="Nonaktifkan Asisten AI?"
        description="Opsi Buat soal dengan AI hilang dari editor soal semua guru. Permintaan yang sedang berjalan tetap diselesaikan. Konfigurasi tetap tersimpan."
        confirmLabel="Nonaktifkan"
        processing={busy}
        onConfirm={() => {
          onDisable();
          setConfirming(false);
        }}
      />
    </section>
  );
}
