#!/usr/bin/env bash
# install.sh — pemasangan pertama Boemi LMS di server sekolah (docs/TRD.md 9, ADR-08, ADR-09).
#
# Jalankan dari folder hasil ekstrak boemi-vX.Y.Z.zip:
#   sudo ./install.sh
# Non-interaktif (CI / operator berpengalaman):
#   sudo ./install.sh --domain ujian.sekolah.sch.id --email it@sekolah.sch.id --tz WIB --yes
#
# Yang dilakukan: cek Docker, RAM, disk → tanya domain, email, zona waktu →
# buat .env dengan rahasia acak (POSTGRES_PASSWORD, IMAGE_URL_SIGNING_KEY,
# AI_SECRET_KEY, SETUP_TOKEN) → tarik image → nyalakan → pasang jadwal backup harian 01.00 WIB
# → cetak alamat wizard https://domain/setup + SETUP_TOKEN.
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ENV_FILE="$DIR/.env"
MIN_MEM_MB=1800      # VPS 2 GB melaporkan ± 1,9 GB
MIN_DISK_GB=38       # VPS 40 GB
HEALTH_TRIES="${HEALTH_TRIES:-90}"
HEALTH_SLEEP="${HEALTH_SLEEP:-2}"
CRON_FILE="${BOEMI_CRON_FILE:-/etc/cron.d/boemi-backup}"

DOMAIN="" EMAIL="" TZ_LABEL="" VERSION="" ASSUME_YES=0 SKIP_CHECKS=0 NO_PULL=0 NO_CRON=0

usage() {
  cat <<'EOF'
Pemakaian: ./install.sh [opsi]
  --domain DOMAIN    domain sekolah, mis. ujian.smpnusantara1.sch.id
  --email EMAIL      email untuk sertifikat HTTPS (Let's Encrypt)
  --tz WIB|WITA|WIT  zona waktu untuk jam di rekap nilai (Excel)
  --version X.Y.Z    versi image (bawaan: isi file VERSION)
  --yes              tanpa pertanyaan; semua nilai wajib lewat opsi
  --skip-checks      lewati cek RAM & disk (tidak disarankan)
  --no-pull          jangan tarik image (image sudah ada di server)
  --no-cron          jangan pasang jadwal backup harian
EOF
}

die() { printf 'GAGAL: %s\n' "$*" >&2; exit 1; }
info() { printf '==> %s\n' "$*"; }

compose() { docker compose --project-directory "$DIR" -f "$DIR/docker-compose.yml" "$@"; }

# env_get KEY: nilai KEY di .env tanpa komentar di ujung baris.
env_get() {
  awk -v k="$1" '
    index($0, k "=") == 1 { v = substr($0, length(k) + 2); sub(/[ \t]+#.*$/, "", v); sub(/[ \t]+$/, "", v); print v; exit }
  ' "$ENV_FILE"
}

# env_set KEY VALUE: ganti baris KEY=… di .env (komentar di baris itu ikut hilang).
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

random_hex() { # jumlah byte
  if command -v openssl >/dev/null 2>&1; then openssl rand -hex "$1"
  else od -An -N"$1" -tx1 /dev/urandom | tr -d ' \n'; fi
}

random_base64() { # jumlah byte
  if command -v openssl >/dev/null 2>&1; then openssl rand -base64 "$1" | tr -d '\n'
  else head -c "$1" /dev/urandom | base64 | tr -d '\n'; fi
}

mem_total_mb() {
  if [ -n "${BOEMI_TEST_MEM_MB:-}" ]; then echo "$BOEMI_TEST_MEM_MB"; return; fi
  if [ -r /proc/meminfo ]; then awk '/^MemTotal:/ { print int($2 / 1024) }' /proc/meminfo
  else echo 0; fi
}

disk_total_gb() {
  if [ -n "${BOEMI_TEST_DISK_GB:-}" ]; then echo "$BOEMI_TEST_DISK_GB"; return; fi
  df -Pk "$DIR" | awk 'NR == 2 { print int($2 / 1024 / 1024) }'
}

tz_offset() {
  case "$(printf '%s' "$1" | tr '[:lower:]' '[:upper:]')" in
    WIB) echo "+07:00" ;;
    WITA) echo "+08:00" ;;
    WIT) echo "+09:00" ;;
    *) return 1 ;;
  esac
}

ask() { # PROMPT VAR_NAME
  local answer
  read -r -p "$1: " answer
  printf -v "$2" '%s' "$answer"
}

wait_health() {
  local _ body
  for _ in $(seq 1 "$HEALTH_TRIES"); do
    if body="$(compose exec -T app curl -fsS http://127.0.0.1:8080/health 2>/dev/null)"; then
      printf '%s\n' "$body"
      return 0
    fi
    sleep "$HEALTH_SLEEP"
  done
  return 1
}

# Jam cron (zona waktu server) yang sama dengan 01.00 WIB (= 18.00 UTC).
backup_cron_hour() {
  local z sign hh mm local_min
  z="${BOEMI_TEST_TZ_OFFSET:-$(date +%z)}"   # mis. +0700
  sign="${z:0:1}"; hh="${z:1:2}"; mm="${z:3:2}"
  local_min=$((10#$hh * 60 + 10#$mm))
  [ "$sign" = "-" ] && local_min=$((-local_min))
  echo $(( (((18 * 60 + local_min) / 60) % 24 + 24) % 24 ))
}

while [ $# -gt 0 ]; do
  case "$1" in
    --domain) DOMAIN="${2:-}"; shift 2 ;;
    --email) EMAIL="${2:-}"; shift 2 ;;
    --tz) TZ_LABEL="${2:-}"; shift 2 ;;
    --version) VERSION="${2:-}"; shift 2 ;;
    --yes|-y) ASSUME_YES=1; shift ;;
    --skip-checks) SKIP_CHECKS=1; shift ;;
    --no-pull) NO_PULL=1; shift ;;
    --no-cron) NO_CRON=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; die "opsi tidak dikenal: $1" ;;
  esac
done

[ -f "$DIR/docker-compose.yml" ] || die "docker-compose.yml tidak ada di $DIR. Jalankan dari folder hasil ekstrak paket rilis."
[ -f "$DIR/.env.example" ] || die ".env.example tidak ada di $DIR."
if [ -e "$ENV_FILE" ]; then
  die "Boemi LMS sudah terpasang di folder ini (.env sudah ada). Untuk memperbarui, jalankan ./upgrade.sh."
fi

if [ -z "$VERSION" ] && [ -f "$DIR/VERSION" ]; then VERSION="$(tr -d ' \n' <"$DIR/VERSION")"; fi
VERSION="${VERSION#v}"
[ -n "$VERSION" ] || die "versi tidak diketahui: isi --version atau file VERSION."

info "Memeriksa server"
command -v docker >/dev/null 2>&1 || die "Docker belum terpasang. Lihat docs/INSTALL.md bagian 'Memasang Docker'."
docker compose version >/dev/null 2>&1 || die "Plugin 'docker compose' belum terpasang. Lihat docs/INSTALL.md."
if [ "$SKIP_CHECKS" -eq 0 ]; then
  mem="$(mem_total_mb)"; disk="$(disk_total_gb)"
  [ "$mem" -ge "$MIN_MEM_MB" ] || die "RAM server ${mem} MB; minimal 2 GB. (Lewati dengan --skip-checks bila yakin.)"
  [ "$disk" -ge "$MIN_DISK_GB" ] || die "Disk server ${disk} GB; minimal 40 GB. (Lewati dengan --skip-checks bila yakin.)"
  info "RAM ${mem} MB, disk ${disk} GB: cukup"
fi

if [ "$ASSUME_YES" -eq 0 ]; then
  [ -n "$DOMAIN" ] || ask "Domain sekolah (mis. ujian.smpnusantara1.sch.id)" DOMAIN
  [ -n "$EMAIL" ] || ask "Email untuk sertifikat HTTPS" EMAIL
  [ -n "$TZ_LABEL" ] || ask "Zona waktu sekolah (WIB/WITA/WIT)" TZ_LABEL
fi
[ -n "$DOMAIN" ] || die "domain wajib diisi (--domain)."
case "$DOMAIN" in
  *[!A-Za-z0-9.-]*|.*|*.) die "domain tidak valid: $DOMAIN" ;;
esac
if [ "$DOMAIN" != "localhost" ]; then
  [ -n "$EMAIL" ] || die "email wajib diisi (--email) untuk sertifikat HTTPS."
fi
TZ_LABEL="${TZ_LABEL:-WIB}"
OFFSET="$(tz_offset "$TZ_LABEL")" || die "zona waktu harus WIB, WITA, atau WIT (bukan '$TZ_LABEL')."

info "Membuat .env dengan rahasia acak"
umask 077
cp "$DIR/.env.example" "$ENV_FILE"
chmod 600 "$ENV_FILE"
POSTGRES_PASSWORD="$(random_hex 24)"
env_set APP_ENV production
env_set APP_VERSION "$VERSION"
env_set APP_DOMAIN "$DOMAIN"
env_set ACME_EMAIL "$EMAIL"
env_set RUST_LOG info
env_set SETUP_TOKEN "$(random_hex 16)"
env_set POSTGRES_PASSWORD "$POSTGRES_PASSWORD"
env_set DATABASE_URL "postgres://boemi:${POSTGRES_PASSWORD}@db:5432/boemi"
env_set COOKIE_SECURE true
env_set IMAGE_URL_SIGNING_KEY "$(random_base64 32)"
AI_SECRET_KEY_VALUE="$(random_base64 32)" || AI_SECRET_KEY_VALUE=""
[ -n "$AI_SECRET_KEY_VALUE" ] || die "AI_SECRET_KEY gagal dibuat: openssl dan /dev/urandom tidak tersedia"
env_set AI_SECRET_KEY "$AI_SECRET_KEY_VALUE"
env_set REPORT_UTC_OFFSET "$OFFSET"
umask 022

BACKUP_DIR="$(env_get BACKUP_DIR)"
BACKUP_DIR="${BACKUP_DIR:-/var/backups/boemi}"
if mkdir -p "$BACKUP_DIR" 2>/dev/null; then
  chmod 711 "$BACKUP_DIR" 2>/dev/null || true  # isi tiap backup tetap 700 (backup.sh)
else
  info "Tidak bisa membuat $BACKUP_DIR (jalankan dengan sudo); backup gagal sampai folder ini ada."
fi

if [ "$NO_PULL" -eq 0 ]; then
  info "Menarik image versi $VERSION"
  compose pull
fi
info "Menyalakan layanan"
compose up -d

info "Menunggu aplikasi siap (migrasi database berjalan otomatis)"
if ! wait_health >/dev/null; then
  compose logs --tail 50 app >&2 || true
  die "aplikasi tidak sehat. Periksa log di atas; lihat docs/INSTALL.md bagian 'Pemecahan masalah'."
fi

if [ "$NO_CRON" -eq 0 ]; then
  hour="$(backup_cron_hour)"
  if { [ "$(id -u)" -eq 0 ] || [ -n "${BOEMI_CRON_FILE:-}" ]; } && [ -d "$(dirname "$CRON_FILE")" ]; then
    cat >"$CRON_FILE" <<EOF
# Backup harian Boemi LMS pukul 01.00 WIB (dipasang oleh install.sh)
SHELL=/bin/bash
PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
0 $hour * * * root cd "$DIR" && ./backup.sh >>/var/log/boemi-backup.log 2>&1
EOF
    chmod 644 "$CRON_FILE"
    info "Jadwal backup harian terpasang ($CRON_FILE, jam $hour.00 waktu server = 01.00 WIB)"
  else
    info "Jadwal backup belum terpasang (perlu sudo). Tambahkan sendiri lewat 'sudo crontab -e':"
    printf '    0 %s * * * cd "%s" && ./backup.sh >>/var/log/boemi-backup.log 2>&1\n' "$hour" "$DIR"
  fi
fi

cat <<EOF

Boemi LMS $VERSION sudah berjalan.

  1. Buka   https://$DOMAIN/setup
  2. Isi token setup berikut, nama sekolah, dan akun super admin:

       $(env_get SETUP_TOKEN)

Token hanya berlaku sampai wizard setup selesai. Simpan file .env baik-baik:
isinya rahasia dan hanya boleh dibaca root. Panduan lengkap: docs/INSTALL.md
EOF
