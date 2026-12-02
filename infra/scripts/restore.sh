#!/usr/bin/env bash
# restore.sh — pulihkan database + gambar Boemi LMS dari folder backup (docs/TRD.md 9).
#
#   ./restore.sh /var/backups/boemi/boemi-20261117-180000
#   ./restore.sh <folder-backup> --version 1.0.0   # rollback setelah upgrade gagal
#   ./restore.sh <folder-backup> --yes             # tanpa konfirmasi (CI)
#
# PERHATIAN: seluruh isi database dan folder gambar saat ini DIGANTI isi backup.
# Dengan --version, APP_VERSION di .env dikembalikan ke versi tersebut dulu
# (jalur rollback): database lama hanya cocok dengan aplikasi versi lama.
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ENV_FILE="$DIR/.env"
HEALTH_TRIES="${HEALTH_TRIES:-90}"
HEALTH_SLEEP="${HEALTH_SLEEP:-2}"

BACKUP="" VERSION="" ASSUME_YES=0 NO_PULL=0

die() { printf 'GAGAL: %s\n' "$*" >&2; exit 1; }
info() { printf '==> %s\n' "$*"; }
compose() { docker compose --project-directory "$DIR" -f "$DIR/docker-compose.yml" "$@"; }

env_get() {
  awk -v k="$1" '
    index($0, k "=") == 1 { v = substr($0, length(k) + 2); sub(/[ \t]+#.*$/, "", v); sub(/[ \t]+$/, "", v); print v; exit }
  ' "$ENV_FILE"
}

env_set() {
  local tmp
  tmp="$(mktemp "$ENV_FILE.XXXXXX")"
  awk -v k="$1" -v v="$2" '
    index($0, k "=") == 1 { if (!done) { print k "=" v; done = 1 } next }
    { print }
    END { if (!done) print k "=" v }
  ' "$ENV_FILE" >"$tmp"
  chmod 600 "$tmp"
  mv "$tmp" "$ENV_FILE"
}

sha256_check() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum -c --quiet SHA256SUMS
  else shasum -a 256 -c --quiet SHA256SUMS; fi
}

wait_health() {
  local _
  for _ in $(seq 1 "$HEALTH_TRIES"); do
    if compose exec -T app curl -fsS http://127.0.0.1:8080/health >/dev/null 2>&1; then return 0; fi
    sleep "$HEALTH_SLEEP"
  done
  return 1
}

wait_db() {
  local _
  for _ in $(seq 1 "$HEALTH_TRIES"); do
    if compose exec -T db pg_isready -U boemi -d postgres >/dev/null 2>&1; then return 0; fi
    sleep "$HEALTH_SLEEP"
  done
  return 1
}

while [ $# -gt 0 ]; do
  case "$1" in
    --version) VERSION="${2:-}"; shift 2 ;;
    --yes|-y) ASSUME_YES=1; shift ;;
    --no-pull) NO_PULL=1; shift ;;
    -h|--help) sed -n '2,11p' "$0"; exit 0 ;;
    -*) die "opsi tidak dikenal: $1" ;;
    *) [ -z "$BACKUP" ] || die "hanya satu folder backup"; BACKUP="$1"; shift ;;
  esac
done

[ -f "$ENV_FILE" ] || die ".env tidak ada di $DIR. Untuk server baru: jalankan install.sh dulu, lalu restore.sh."
[ -n "$BACKUP" ] || die "sebutkan folder backup, mis. ./restore.sh /var/backups/boemi/boemi-20261117-180000"
[ -d "$BACKUP" ] || die "folder backup tidak ada: $BACKUP"
BACKUP="$(cd "$BACKUP" && pwd)"
for f in db.dump images.tar.gz SHA256SUMS; do
  [ -f "$BACKUP/$f" ] || die "$f tidak ada di $BACKUP"
done
info "Memeriksa checksum backup"
(cd "$BACKUP" && sha256_check) || die "checksum backup tidak cocok; file rusak atau tidak lengkap."
IMAGE_DIR="$(env_get IMAGE_STORAGE_DIR)"; IMAGE_DIR="${IMAGE_DIR:-/var/lib/boemi/images}"
BACKUP_VERSION="$(tr -d ' \n' <"$BACKUP/VERSION" 2>/dev/null || echo unknown)"
VERSION="${VERSION#v}"

cat <<EOF
Backup     : $BACKUP (dibuat oleh versi $BACKUP_VERSION)
Versi app  : ${VERSION:-$(env_get APP_VERSION)} ${VERSION:+(APP_VERSION diubah)}
SELURUH data saat ini (database + gambar) akan DIGANTI isi backup ini.
EOF
if [ "$ASSUME_YES" -eq 0 ]; then
  read -r -p "Ketik PULIHKAN untuk melanjutkan: " answer
  [ "$answer" = "PULIHKAN" ] || die "dibatalkan."
fi

if [ -n "$VERSION" ]; then
  env_set APP_VERSION "$VERSION"
  if [ "$NO_PULL" -eq 0 ]; then
    info "Menarik image versi $VERSION"
    compose pull
  fi
fi

info "Menghentikan aplikasi"
compose up -d db
wait_db || die "database tidak siap."
compose stop web app

info "Membuat ulang database dari backup"
compose exec -T db dropdb -U boemi --if-exists --force boemi
compose exec -T db createdb -U boemi -O boemi boemi
compose exec -T db pg_restore -U boemi -d boemi --no-owner --exit-on-error <"$BACKUP/db.dump"

info "Memulihkan folder gambar"
compose run --rm --no-deps -T --entrypoint sh app -c \
  "find '$IMAGE_DIR' -mindepth 1 -delete && tar xzf - -C '$IMAGE_DIR'" <"$BACKUP/images.tar.gz"

info "Menyalakan layanan"
compose up -d
wait_health || { compose logs --tail 50 app >&2 || true; die "aplikasi tidak sehat setelah restore."; }
info "Restore selesai dari $(basename "$BACKUP")"
