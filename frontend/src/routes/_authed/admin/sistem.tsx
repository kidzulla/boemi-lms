import { useQuery } from "@tanstack/react-query";
import { createFileRoute } from "@tanstack/react-router";

import { PageHeader } from "@/components/admin/PageHeader";
import { Banner } from "@/components/ui/banner";
import { StatCard } from "@/components/ui/stat-card";
import { systemQueryOptions } from "@/lib/admin/queries";
import {
  BACKUP_MESSAGES,
  backupHealth,
  diskWarning,
  formatBytes,
  formatDateTime,
  updateCaption,
} from "@/lib/admin/system";
import { usePageTitle } from "@/lib/branding/BrandingProvider";

export const Route = createFileRoute("/_authed/admin/sistem")({
  component: SystemPage,
});

/** /admin/sistem (ADR-09): versi, versi baru, backup terakhir, sisa disk. */
function SystemPage() {
  usePageTitle("Sistem");
  const system = useQuery(systemQueryOptions);
  const s = system.data;
  const loading = system.isPending;
  const backup = s ? backupHealth(s) : "ok";

  return (
    <>
      <PageHeader
        title="Sistem"
        description="Versi aplikasi, backup, dan ruang disk server. Panduan lengkap ada di docs/INSTALL.md paket rilis."
      />

      {system.isError ? (
        <Banner variant="warning">Info sistem tidak bisa dimuat. Muat ulang halaman.</Banner>
      ) : null}
      {s && backup !== "ok" ? <Banner variant="warning">{BACKUP_MESSAGES[backup]}</Banner> : null}
      {s && diskWarning(s) ? (
        <Banner variant="warning">
          Disk server sudah terpakai {s.disk?.used_percent}%. Hapus backup lama atau image Docker
          yang tidak dipakai, atau tambah kapasitas disk.
        </Banner>
      ) : null}
      {s?.update.status === "available" ? (
        <Banner variant="info" title={`Versi ${s.update.latest_version ?? "baru"} tersedia`}>
          Perbarui di luar jam ujian dengan ./upgrade.sh (docs/INSTALL.md bagian 9).
          {s.update.release_url ? (
            <>
              {" "}
              <a
                className="font-medium underline"
                href={s.update.release_url}
                target="_blank"
                rel="noreferrer"
              >
                Lihat catatan rilis
              </a>
            </>
          ) : null}
        </Banner>
      ) : null}

      <div className="grid gap-4 sm:grid-cols-3">
        <StatCard
          label="Versi terpasang"
          value={s?.app_version ?? ""}
          caption={s ? updateCaption(s) : undefined}
          loading={loading}
        />
        <StatCard
          label="Backup terakhir"
          value={s?.backup.last_success_at ? formatDateTime(s.backup.last_success_at) : "Belum ada"}
          caption={
            s?.backup.last_failure_at
              ? `Gagal terakhir: ${formatDateTime(s.backup.last_failure_at)}`
              : "Otomatis tiap hari pukul 01.00 WIB"
          }
          loading={loading}
        />
        <StatCard
          label="Sisa disk"
          value={s?.disk ? formatBytes(s.disk.free_bytes) : "Tidak terbaca"}
          caption={
            s?.disk
              ? `dari ${formatBytes(s.disk.total_bytes)} · ${s.disk.used_percent}% terpakai`
              : undefined
          }
          loading={loading}
        />
      </div>
    </>
  );
}
