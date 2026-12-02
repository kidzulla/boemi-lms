#!/usr/bin/env bash
# upgrade.sh — perbarui Boemi LMS ke versi lain (docs/TRD.md 9, ADR-09).
#
# Cara pakai: ekstrak paket rilis baru boemi-vX.Y.Z.zip di atas folder
# instalasi (file .env tetap), lalu:
#   sudo ./upgrade.sh            # versi target = isi file VERSION paket baru
#   sudo ./upgrade.sh 1.2.0      # versi tertentu
#   sudo ./upgrade.sh --force    # tetap jalan walau ada room Aktif (tidak disarankan)
#
# Urutan: tolak bila ada room Aktif → backup.sh → ganti APP_VERSION → tarik
# image → nyalakan ulang (migrasi DB berjalan otomatis saat aplikasi start) →
# tunggu /health melaporkan versi baru. Gagal? Perintah rollback dicetak.
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ENV_FILE="$DIR/.env"
HEALTH_TRIES="${HEALTH_TRIES:-90}"
HEALTH_SLEEP="${HEALTH_SLEEP:-2}"

TARGET="" FORCE=0 NO_PULL=0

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

# Variabel yang baru muncul di .env.example paket ini tetapi belum ada di .env
# (instalasi lama) ditambahkan dengan nilai bawaannya. Yang bernilai kosong
# (rahasia, opsi opsional) dilewati; nilai yang sudah ada tidak pernah diubah.
add_new_env_vars() {
  local example="$DIR/.env.example" key val
  [ -f "$example" ] || return 0
  while IFS= read -r key; do
    grep -q "^$key=" "$ENV_FILE" && continue
    val="$(ENV_FILE="$example" env_get "$key")"
    [ -n "$val" ] || continue
    env_set "$key" "$val"
    info "Variabel baru di .env: $key=$val"
  done < <(awk -F= '/^[A-Z][A-Z0-9_]*=/ { print $1 }' "$example")
}

random_base64() { # jumlah byte
  if command -v openssl >/dev/null 2>&1; then openssl rand -base64 "$1" | tr -d '\n'
  else head -c "$1" /dev/urandom | base64 | tr -d '\n'; fi
}

# AI_SECRET_KEY (S16, ADR-20) mengenkripsi API key penyedia AI di database.
# add_new_env_vars melewati variabel kosong, jadi instalasi lama mendapat kunci
# di sini: dibuat sekali bila belum ada atau kosong. Nilai yang sudah ada tidak
# pernah ditimpa, karena mengganti kunci membuat API key tersimpan tak terbaca.
# Nilainya tidak pernah dicetak.
ensure_ai_secret_key() {
  [ -z "$(env_get AI_SECRET_KEY)" ] || return 0
  local key
  # Dipisah dari env_set supaya kegagalan pembangkit acak tidak menulis nilai kosong.
  key="$(random_base64 32)" || key=""
  [ -n "$key" ] || die "AI_SECRET_KEY gagal dibuat: openssl dan /dev/urandom tidak tersedia"
  env_set AI_SECRET_KEY "$key"
  info "AI_SECRET_KEY dibuat di .env (kunci enkripsi Asisten AI). Ikutkan .env dalam cadangan Anda."
}

# Menunggu /health melaporkan versi $1.
wait_version() {
  local _ body
  for _ in $(seq 1 "$HEALTH_TRIES"); do
    if body="$(compose exec -T app curl -fsS http://127.0.0.1:8080/health 2>/dev/null)" &&
      printf '%s' "$body" | grep -q "\"version\":\"$1\""; then
      return 0
    fi
    sleep "$HEALTH_SLEEP"
  done
  return 1
}

while [ $# -gt 0 ]; do
  case "$1" in
    --force) FORCE=1; shift ;;
    --no-pull) NO_PULL=1; shift ;;
    -h|--help) sed -n '2,13p' "$0"; exit 0 ;;
    -*) die "opsi tidak dikenal: $1" ;;
    *) [ -z "$TARGET" ] || die "hanya satu versi target"; TARGET="$1"; shift ;;
  esac
done

[ -f "$ENV_FILE" ] || die ".env tidak ada di $DIR; Boemi LMS belum terpasang di sini (pakai install.sh)."
# Instalasi sebelum ganti nama (Quiziz 1.3.x atau lebih lama) memakai nama
# database, volume Docker, dan folder yang lama. Upgrade di tempat akan
# menyalakan database KOSONG di volume baru, jadi ditolak sebelum apa pun berubah.
case "$(env_get DATABASE_URL)" in
  *quiziz*) die "instalasi ini masih memakai nama lama (Quiziz) dan tidak bisa di-upgrade di tempat. Data Anda aman dan belum diubah. Ikuti docs/INSTALL.md bagian 9.1 (Pindah dari Quiziz)." ;;
esac
if [ -z "$TARGET" ] && [ -f "$DIR/VERSION" ]; then TARGET="$(tr -d ' \n' <"$DIR/VERSION")"; fi
TARGET="${TARGET#v}"
[ -n "$TARGET" ] || die "versi target tidak diketahui: ./upgrade.sh X.Y.Z"
case "$TARGET" in *[!A-Za-z0-9._-]*) die "versi tidak valid: $TARGET" ;; esac
CURRENT="$(env_get APP_VERSION)"
info "Upgrade Boemi LMS $CURRENT → $TARGET"

info "Memeriksa room Aktif"
active="$(compose exec -T db psql -U boemi -d boemi -tAc "SELECT count(*) FROM rooms WHERE status = 'active'" | tr -d '[:space:]')"
case "$active" in ''|*[!0-9]*) die "tidak bisa membaca jumlah room Aktif dari database (hasil: '$active')." ;; esac
if [ "$active" -gt 0 ]; then
  if [ "$FORCE" -eq 1 ]; then
    info "PERINGATAN: $active room Aktif; upgrade dipaksa (--force). Siswa yang sedang ujian akan terputus sebentar."
  else
    die "ada $active room Aktif. Tunggu ujian selesai atau minta guru menutup/menonaktifkan room, lalu ulangi. (Paksa dengan --force.)"
  fi
fi

info "Backup sebelum upgrade"
backup_out="$("$DIR/backup.sh")" || die "backup gagal; upgrade dibatalkan."
printf '%s\n' "$backup_out"
backup_name="$(printf '%s\n' "$backup_out" | sed -n 's/^==> Backup selesai: //p' | tail -n 1)"
BACKUP_DIR="$(env_get BACKUP_DIR)"; BACKUP_DIR="${BACKUP_DIR:-/var/backups/boemi}"
ROLLBACK="./restore.sh \"$BACKUP_DIR/$backup_name\" --version $CURRENT"

env_set APP_VERSION "$TARGET"
add_new_env_vars
ensure_ai_secret_key
if [ "$NO_PULL" -eq 0 ]; then
  info "Menarik image versi $TARGET"
  if ! compose pull; then
    env_set APP_VERSION "$CURRENT"
    die "image versi $TARGET tidak bisa ditarik; APP_VERSION dikembalikan ke $CURRENT. Data tidak berubah."
  fi
fi

info "Menyalakan ulang dengan versi $TARGET (migrasi database berjalan otomatis)"
compose up -d
if ! wait_version "$TARGET"; then
  compose logs --tail 50 app >&2 || true
  cat >&2 <<EOF
GAGAL: aplikasi versi $TARGET tidak sehat. Untuk kembali ke versi $CURRENT
beserta data sebelum upgrade, jalankan:

    $ROLLBACK
EOF
  exit 1
fi

docker image prune -f >/dev/null 2>&1 || true
info "Upgrade selesai: Boemi LMS $TARGET berjalan. Backup sebelum upgrade: $BACKUP_DIR/$backup_name"
