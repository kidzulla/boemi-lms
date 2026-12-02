#!/usr/bin/env bash
# Uji upgrade & restore dengan Docker sungguhan (docs/TRD.md 9 langkah 6, S9):
# pasang rilis lama + seed demo → upgrade.sh ke rilis baru → smoke test →
# backup.sh → rusak data → restore.sh (rollback ke versi lama) → smoke test.
#
#   infra/scripts/ci/upgrade-test.sh <lama.zip> <baru.zip> [--pull]
#
# Tanpa rilis sebelumnya (rilis pertama), isi <lama.zip> = <baru.zip>: jalurnya
# tetap teruji (install, upgrade ke versi yang sama, backup, restore).
# --pull: tarik image dari registry (CI); tanpa itu image harus sudah ada lokal.
set -euo pipefail

OLD_ZIP="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
NEW_ZIP="$(cd "$(dirname "$2")" && pwd)/$(basename "$2")"
PULL="--no-pull"; [ "${3:-}" = "--pull" ] && PULL=""
WORK="$(mktemp -d "${E2E_WORKDIR:-${RUNNER_TEMP:-$HOME}}/boemi-upgrade.XXXXXX")"
INSTALL="$WORK/boemi"
export HEALTH_TRIES=120 HEALTH_SLEEP=1

info() { printf '\n==> %s\n' "$*"; }
die() { printf 'GAGAL: %s\n' "$*" >&2; exit 1; }
compose() { docker compose --project-directory "$INSTALL" -f "$INSTALL/docker-compose.yml" "$@"; }
sql() { compose exec -T db psql -U boemi -d boemi -tAc "$1" | tr -d '[:space:]'; }
version_of() { unzip -p "$1" '*/VERSION' | tr -d '[:space:]'; }
trap 'compose down -v --remove-orphans >/dev/null 2>&1 || true; rm -rf "$WORK"' EXIT

smoke() { # versi yang diharapkan
  local health code
  health="$(curl -fsSk https://localhost/health)" || die "/health lewat Caddy gagal"
  printf '%s' "$health" | grep -q "\"version\":\"$1\"" || die "versi /health bukan $1: $health"
  code="$(curl -sk -o /dev/null -w '%{http_code}' -X POST https://localhost/api/v1/auth/login \
    -H 'content-type: application/json' -H 'x-requested-with: ci' \
    -d '{"username":"siswa.7a.02","password":"boemi-dev"}')"
  [ "$code" = 200 ] || die "login siswa demo gagal ($code)"
  [ "$(curl -sk -o /dev/null -w '%{http_code}' https://localhost/login)" = 200 ] || die "halaman SPA gagal"
  info "smoke $1 OK"
}

OLD="$(version_of "$OLD_ZIP")"; NEW="$(version_of "$NEW_ZIP")"
info "Pasang rilis lama $OLD"
(cd "$WORK" && unzip -q "$OLD_ZIP" && mv "boemi-v$OLD" boemi)
sed -i.bak "s|^BACKUP_DIR=.*|BACKUP_DIR=$WORK/backups|" "$INSTALL/.env.example"
# shellcheck disable=SC2086
"$INSTALL/install.sh" --domain localhost --tz WIB --yes --skip-checks --no-cron $PULL
compose exec -T -e APP_ENV=staging app boemi-seed --profile demo
smoke "$OLD"
answers="$(sql 'SELECT count(*) FROM attempt_answers')"
attempts="$(sql 'SELECT count(*) FROM attempts')"
[ "$answers" -gt 0 ] || die "seed demo tidak menghasilkan jawaban"

info "Upgrade $OLD → $NEW (paket baru diekstrak di atas instalasi, seperti INSTALL.md)"
(cd "$WORK" && unzip -qo "$NEW_ZIP")
if [ "$OLD" != "$NEW" ]; then cp -R "$WORK/boemi-v$NEW/." "$INSTALL/"; fi
# shellcheck disable=SC2086
if "$INSTALL/upgrade.sh" $PULL >/dev/null 2>&1; then die "upgrade harus menolak saat ada room Aktif (seed demo)"; fi
# shellcheck disable=SC2086
"$INSTALL/upgrade.sh" --force $PULL
smoke "$NEW"
[ "$(sql 'SELECT count(*) FROM attempt_answers')" = "$answers" ] || die "jawaban berubah setelah upgrade"
[ "$(sql 'SELECT count(*) FROM attempts')" = "$attempts" ] || die "attempt berubah setelah upgrade"
pre_upgrade="$(find "$WORK/backups" -mindepth 1 -maxdepth 1 -type d -name 'boemi-*' | sort | tail -n 1)"
[ -n "$pre_upgrade" ] || die "upgrade.sh tidak membuat backup"

info "Backup manual, rusak data, lalu restore backup itu"
sleep 1
"$INSTALL/backup.sh"
latest="$(find "$WORK/backups" -mindepth 1 -maxdepth 1 -type d -name 'boemi-*' | sort | tail -n 1)"
# /admin/system membaca penanda backup lewat mount hanya-baca (ADR-09).
jar="$WORK/admin.cookies"
curl -sk -c "$jar" -o /dev/null -X POST https://localhost/api/v1/auth/login \
  -H 'content-type: application/json' -H 'x-requested-with: ci' \
  -d '{"username":"superadmin","password":"boemi-dev"}'
system="$(curl -fsSk -b "$jar" https://localhost/api/v1/admin/system)" || die "/admin/system gagal"
printf '%s' "$system" | grep -q '"readable":true' || die "folder backup tidak terbaca aplikasi: $system"
printf '%s' "$system" | grep -q '"last_success_at":"20' || die "waktu backup terakhir kosong: $system"
info "/admin/system melihat backup terakhir"
# upgrade.sh menambahkan UPDATE_CHECK_URL dari .env.example paket baru ke .env
# instalasi lama; cek versi baru boleh gagal (tanpa internet) tetapi halaman
# tetap tampil dan statusnya bukan not_configured.
if grep -q '^UPDATE_CHECK_URL=https://' "$INSTALL/.env.example"; then
  grep -q '^UPDATE_CHECK_URL=https://' "$INSTALL/.env" || die "UPDATE_CHECK_URL tidak ditambahkan ke .env"
  printf '%s' "$system" | grep -q '"status":"not_configured"' && die "cek versi baru belum aktif: $system"
  info "cek versi baru aktif: $(printf '%s' "$system" | grep -o '"update":{[^}]*}')"
fi
sql "DELETE FROM attempt_answers" >/dev/null
compose exec -T app sh -c 'find /var/lib/boemi/images -type f -delete'
"$INSTALL/restore.sh" "$latest" --yes
smoke "$NEW"
[ "$(sql 'SELECT count(*) FROM attempt_answers')" = "$answers" ] || die "restore tidak memulihkan jawaban"
[ "$(compose exec -T app sh -c 'find /var/lib/boemi/images -type f | wc -l' | tr -d '[:space:]')" -gt 0 ] ||
  die "restore tidak memulihkan gambar"

info "Rollback ke $OLD dari backup sebelum upgrade"
# shellcheck disable=SC2086
"$INSTALL/restore.sh" "$pre_upgrade" --version "$OLD" --yes $PULL
smoke "$OLD"
[ "$(sql 'SELECT count(*) FROM attempt_answers')" = "$answers" ] || die "rollback tidak memulihkan jawaban"

info "Uji upgrade & restore $OLD → $NEW lulus"
