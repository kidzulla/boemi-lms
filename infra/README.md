# infra/

- `Caddyfile` — reverse proxy + SPA statis, dipakai image `boemi-web` (paket rilis juga me-mount salinannya). Menimpa `X-Forwarded-For` dengan IP klien asli, tidak mem-buffer stream SSE pengawas, tidak meneruskan `/metrics`.
- `docker/api.Dockerfile`, `docker/web.Dockerfile` — image yang dibangun CI (multi-arch) dan `make release-image`. Image api berisi `boemi-api`, `boemi-admin`, `boemi-seed`.
- `scripts/install.sh`, `upgrade.sh`, `backup.sh`, `restore.sh` — isi paket rilis (ADR-09); panduan pemakaian di `docs/INSTALL.md`.
- `scripts/build-release.sh` — merakit `dist/boemi-vX.Y.Z.zip` + arsip source (`make release-package VERSION=v1.0.0 ORG=nama-org`).
- `scripts/mirror-public.sh` — menyalin satu rilis ke repo publik sebagai satu commit + tag, tanpa path di `.github/mirror-exclude` (ADR-24; job CI `mirror`).
- `scripts/tests/run.sh` — tes skrip rilis dengan stub `docker` (`make test-infra`).
- `scripts/ci/e2e.sh`, `scripts/ci/upgrade-test.sh` — E2E Playwright dan uji upgrade/backup/restore dengan Docker sungguhan (job CI `e2e` dan `release`; bisa dijalankan lokal).
- `docs/INSTALL.md` — panduan operator sekolah (ikut paket rilis sebagai `docs/INSTALL.md`).

## Metrik internal

`/metrics` (format Prometheus) hanya ada di listener `METRICS_ADDR` (bawaan `127.0.0.1:9100` di dalam container `app`), tidak pernah lewat Caddy:

```bash
docker compose exec app curl -s localhost:9100/metrics
```

Seri: `boemi_http_request_duration_seconds` (histogram per route), `boemi_http_responses_total` (per kelas status), `boemi_attempts_in_progress`, `boemi_autosubmit_lag_seconds`, `boemi_db_pool_connections`, `boemi_db_pool_max`, `boemi_db_up`, `boemi_app_info`.

## Housekeeping

Tiap jam proses API menghapus sesi kedaluwarsa dan menyiapkan partisi bulanan `audit_logs` untuk 2 bulan ke depan (bulan berjalan tetap di `audit_logs_default`). Partisi lama belum dihapus otomatis (retensi belum ditetapkan TRD).

## CLI operator: `boemi-admin`

Binary kedua di image `boemi-api` (ADR-08, ADR-11). Dijalankan di server sekolah:

```bash
docker compose exec app boemi-admin reset-superadmin
```

Meminta password baru dua kali (minimal 8 karakter), lalu memperbarui satu-satunya
akun super admin, mengosongkan kunci login, dan menghapus semua sesinya.
Opsi: `--username NAMA_BARU` mengganti username; `--password-stdin` membaca
password dari stdin (untuk otomasi). Cache sesi di proses API bertahan paling
lama 60 detik setelah reset.
