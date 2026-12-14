#!/usr/bin/env bash
# E2E Playwright terhadap stack Docker sungguhan yang dipasang dari paket rilis
# (pengganti deploy staging, docs/TRD.md 9 langkah 5). Dipakai CI dan lokal.
#
#   infra/scripts/ci/e2e.sh dist/boemi-vX.Y.Z.zip
#
# Syarat: image ghcr.io/<org>/boemi-{api,web}:X.Y.Z sudah ada di Docker lokal,
# port 80/443 bebas, browser Playwright terpasang di frontend/.
# Dua fase karena datanya berbeda:
#   A. instalasi kosong + SETUP_TOKEN=test-setup-token → login.spec, admin-s2.spec
#   B. instalasi baru + seed demo → cek SSE lewat Caddy (S13), spec S3–S8, S11–S13, S21
# E2E_ONLY=A atau E2E_ONLY=B menjalankan satu fase saja (debug).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
ZIP="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
# Colima (macOS) hanya me-mount $HOME ke VM; di CI cukup RUNNER_TEMP.
WORK="$(mktemp -d "${E2E_WORKDIR:-${RUNNER_TEMP:-$HOME}}/boemi-e2e.XXXXXX")"
INSTALL="$WORK/boemi"
export HEALTH_TRIES=120 HEALTH_SLEEP=1

info() { printf '\n==> %s\n' "$*"; }
die() { printf 'GAGAL: %s\n' "$*" >&2; exit 1; }
compose() { docker compose --project-directory "$INSTALL" -f "$INSTALL/docker-compose.yml" "$@"; }

teardown() {
  if [ -f "$INSTALL/docker-compose.yml" ]; then compose down -v --remove-orphans >/dev/null 2>&1 || true; fi
  rm -rf "$INSTALL"
}
trap 'teardown; rm -rf "$WORK"' EXIT

fresh_install() {
  teardown
  (cd "$WORK" && unzip -q "$ZIP" && mv boemi-v* boemi)
  sed -i.bak "s|^BACKUP_DIR=.*|BACKUP_DIR=$WORK/backups|" "$INSTALL/.env.example"
  "$INSTALL/install.sh" --domain localhost --tz WIB --yes --skip-checks --no-pull --no-cron >/dev/null
}

playwright() {
  (cd "$ROOT/frontend" && E2E_BASE_URL=https://localhost E2E_IGNORE_HTTPS_ERRORS=1 \
    pnpm exec playwright test --workers=1 "$@")
}

# S13 (docs/TRD.md 6.11 Infrastruktur): stream SSE pengawas lewat Caddy harus
# langsung mengalir (snapshot dalam 5 detik) dan tidak pernah dikompresi,
# walau klien menerima gzip/zstd. curl berhenti sendiri (-m 5): stream tidak
# pernah selesai, jadi kode keluar 28 memang diharapkan.
sse_through_caddy() {
  local jar="$WORK/pengawas.cookies" head="$WORK/sse.headers" body="$WORK/sse.body"
  curl -sk -c "$jar" -o /dev/null -X POST https://localhost/api/v1/auth/login \
    -H 'content-type: application/json' -H 'x-requested-with: ci' \
    -d '{"username":"pengawas.01","password":"boemi-dev"}'
  curl -sk -N -b "$jar" -H 'accept-encoding: gzip, zstd' -D "$head" -o "$body" -m 5 \
    https://localhost/api/v1/monitor/events || true
  grep -qi '^content-type: text/event-stream' "$head" || die "SSE bukan text/event-stream: $(cat "$head")"
  if grep -qi '^content-encoding:' "$head"; then die "Caddy mengompres stream SSE: $(cat "$head")"; fi
  grep -q '^event: snapshot' "$body" || die "snapshot SSE tidak sampai lewat Caddy dalam 5 detik"
  info "SSE lewat Caddy mengalir tanpa kompresi"
}

ONLY="${E2E_ONLY:-}"

if [ "$ONLY" != B ]; then
info "Fase A: instalasi kosong, wizard setup + super admin"
fresh_install
sed -i.bak 's|^SETUP_TOKEN=.*|SETUP_TOKEN=test-setup-token|' "$INSTALL/.env"
compose up -d --force-recreate app >/dev/null
for _ in $(seq 1 120); do
  compose exec -T app curl -fsS http://127.0.0.1:8080/health >/dev/null 2>&1 && break
  sleep 1
done
# Berurutan: admin-s2 butuh super admin yang dibuat login.spec.
playwright login.spec.ts
playwright admin-s2.spec.ts admin-s9.spec.ts admin-s10.spec.ts

# S16 (ADR-20): Asisten AI dengan provider tiruan di dalam proses. Provider
# tiruan hanya diterima saat APP_ENV=development (aplikasi menolak start selain
# itu), jadi langkah ini memakai .env tersendiri di akhir fase A; instalasi
# produksi di atas sudah diuji lebih dulu. Tidak ada panggilan ke API berbayar.
info "Fase A (S16): Asisten AI dengan provider tiruan"
sed -i.bak 's|^APP_ENV=.*|APP_ENV=development|; s|^AI_FAKE_PROVIDER=.*|AI_FAKE_PROVIDER=true|' "$INSTALL/.env"
grep -q '^AI_FAKE_PROVIDER=true' "$INSTALL/.env" || echo "AI_FAKE_PROVIDER=true" >>"$INSTALL/.env"
grep -q '^AI_SECRET_KEY=.\+' "$INSTALL/.env" || die "install.sh tidak membuat AI_SECRET_KEY"
compose up -d --force-recreate app >/dev/null
for _ in $(seq 1 120); do
  compose exec -T app curl -fsS http://127.0.0.1:8080/health >/dev/null 2>&1 && break
  sleep 1
done
playwright admin-s16.spec.ts
# S19: guru membuat soal dengan AI (provider tiruan yang sama).
playwright guru-s19.spec.ts
# S20: gambar pada draf soal AI (provider tiruan menggambar soal ganjil).
playwright guru-s20.spec.ts
fi

if [ "$ONLY" != A ]; then
info "Fase B: instalasi baru + seed demo"
fresh_install
compose exec -T -e APP_ENV=staging app boemi-seed --profile demo
sse_through_caddy
playwright guru-s3.spec.ts guru-s4.spec.ts guru-s8.spec.ts siswa-s5.spec.ts siswa-s6.spec.ts siswa-s7.spec.ts \
  pengawas-s11.spec.ts guru-pengawas-s12.spec.ts pengawas-s13.spec.ts guru-s21.spec.ts
fi

info "E2E selesai"
