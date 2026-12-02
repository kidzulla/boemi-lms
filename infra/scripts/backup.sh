#!/usr/bin/env bash
# backup.sh — dump database + arsip folder gambar Boemi LMS (docs/TRD.md 9).
#
#   ./backup.sh            # dijalankan cron harian 01.00 WIB (dipasang install.sh)
#   ./backup.sh --keep 3   # simpan 3 backup lokal terakhir (bawaan 2)
#
# Hasil: $BACKUP_DIR/boemi-YYYYmmdd-HHMMSS/{db.dump, images.tar.gz, VERSION, SHA256SUMS}
# Lokal hanya menyimpan 2 backup terakhir (anggaran disk 40 GB, TRD 8); salinan
# utama sebaiknya di luar server: isi BACKUP_RCLONE_REMOTE di .env (rclone),
# retensi di sana 7 harian + 4 mingguan. Untuk enkripsi, arahkan ke remote
# rclone bertipe "crypt" (lihat docs/INSTALL.md).
#
# Keluar dengan kode bukan 0 bila gagal dan menulis $BACKUP_DIR/last-failure,
# supaya monitor/alert bisa mendeteksi "backup harian gagal" (TRD 8).
set -Eeuo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ENV_FILE="$DIR/.env"
KEEP_LOCAL=2
KEEP_DAILY=7
KEEP_WEEKLY=4

die() { printf 'GAGAL: %s\n' "$*" >&2; exit 1; }
info() { printf '==> %s\n' "$*"; }
compose() { docker compose --project-directory "$DIR" -f "$DIR/docker-compose.yml" "$@"; }

env_get() {
  awk -v k="$1" '
    index($0, k "=") == 1 { v = substr($0, length(k) + 2); sub(/[ \t]+#.*$/, "", v); sub(/[ \t]+$/, "", v); print v; exit }
  ' "$ENV_FILE"
}

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$@"; else shasum -a 256 "$@"; fi
}

while [ $# -gt 0 ]; do
  case "$1" in
    --keep) KEEP_LOCAL="${2:-}"; shift 2 ;;
    -h|--help) sed -n '2,15p' "$0"; exit 0 ;;
    *) die "opsi tidak dikenal: $1" ;;
  esac
done
case "$KEEP_LOCAL" in ''|*[!0-9]*|0) die "--keep harus angka >= 1" ;; esac

[ -f "$ENV_FILE" ] || die ".env tidak ada di $DIR; jalankan install.sh dulu."
BACKUP_DIR="$(env_get BACKUP_DIR)"; BACKUP_DIR="${BACKUP_DIR:-/var/backups/boemi}"
IMAGE_DIR="$(env_get IMAGE_STORAGE_DIR)"; IMAGE_DIR="${IMAGE_DIR:-/var/lib/boemi/images}"
REMOTE="$(env_get BACKUP_RCLONE_REMOTE)"
VERSION="$(env_get APP_VERSION)"

mkdir -p "$BACKUP_DIR"
# 711: aplikasi (uid lain, mount hanya-baca) bisa membaca penanda waktu tetapi
# tidak bisa mendaftar isi folder; tiap backup sendiri tetap 700.
chmod 711 "$BACKUP_DIR" 2>/dev/null || true
NAME="boemi-$(date -u +%Y%m%d-%H%M%S)"
WORK="$BACKUP_DIR/.$NAME.partial"
TARGET="$BACKUP_DIR/$NAME"

fail() {
  rm -rf "$WORK"
  date -u +%Y-%m-%dT%H:%M:%SZ >"$BACKUP_DIR/last-failure" 2>/dev/null || true
  chmod 644 "$BACKUP_DIR/last-failure" 2>/dev/null || true
  die "backup $NAME tidak selesai: $*"
}
trap 'fail "perintah gagal (baris $LINENO)"' ERR

umask 077
mkdir -p "$WORK"

info "Dump database"
compose exec -T db pg_dump -U boemi -d boemi -Fc --no-owner >"$WORK/db.dump"
[ -s "$WORK/db.dump" ] || fail "dump database kosong"

info "Arsip folder gambar"
if [ -n "$(compose ps -q --status running app 2>/dev/null)" ]; then
  compose exec -T app tar czf - -C "$IMAGE_DIR" . >"$WORK/images.tar.gz"
else
  compose run --rm --no-deps -T --entrypoint tar app czf - -C "$IMAGE_DIR" . >"$WORK/images.tar.gz"
fi

printf '%s\n' "${VERSION:-unknown}" >"$WORK/VERSION"
(cd "$WORK" && sha256_of db.dump images.tar.gz VERSION >SHA256SUMS)
mv "$WORK" "$TARGET"
info "Backup lokal: $TARGET ($(du -sh "$TARGET" | cut -f1))"

# Retensi lokal: hanya KEEP_LOCAL backup terbaru.
find "$BACKUP_DIR" -mindepth 1 -maxdepth 1 -type d -name 'boemi-*' | sort -r | tail -n +"$((KEEP_LOCAL + 1))" |
  while IFS= read -r d; do
    rm -rf "$d"
    info "Backup lokal lama dihapus: $(basename "$d")"
  done

if [ -n "$REMOTE" ]; then
  command -v rclone >/dev/null 2>&1 || fail "BACKUP_RCLONE_REMOTE diisi tetapi rclone belum terpasang"
  info "Salin ke $REMOTE/daily/$NAME"
  rclone copy "$TARGET" "$REMOTE/daily/$NAME"
  if [ "$(date -u +%u)" = "7" ]; then
    info "Salin mingguan ke $REMOTE/weekly/$NAME"
    rclone copy "$TARGET" "$REMOTE/weekly/$NAME"
  fi
  for kind in daily weekly; do
    keep=$KEEP_DAILY; [ "$kind" = weekly ] && keep=$KEEP_WEEKLY
    { rclone lsf --dirs-only "$REMOTE/$kind" 2>/dev/null || true; } | sed 's:/$::' | { grep '^boemi-' || true; } |
      sort -r | tail -n +"$((keep + 1))" |
      while IFS= read -r d; do
        rclone purge "$REMOTE/$kind/$d"
        info "Backup $kind lama di remote dihapus: $d"
      done
  done
fi

trap - ERR
date -u +%Y-%m-%dT%H:%M:%SZ >"$BACKUP_DIR/last-success"
chmod 644 "$BACKUP_DIR/last-success"
rm -f "$BACKUP_DIR/last-failure"
info "Backup selesai: $NAME"
