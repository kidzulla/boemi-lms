#!/usr/bin/env bash
# Tes skrip paket rilis (install/upgrade/backup/restore) tanpa Docker sungguhan:
# `docker` diganti stub yang mencatat argumen dan menjawab seperlunya.
# Dijalankan oleh `make test-infra` (bagian dari `make test`) dan CI.
# Uji dengan Docker sungguhan: docs/RELEASE_CHECKLIST.md dan job CI upgrade-test.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SCRIPTS="$(cd "$HERE/.." && pwd)"
ROOT="$(cd "$SCRIPTS/../.." && pwd)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

PASS=0 FAIL=0
ok() { PASS=$((PASS + 1)); printf '  ok   %s\n' "$1"; }
bad() { FAIL=$((FAIL + 1)); printf '  GAGAL %s\n' "$1"; }
check() { # DESKRIPSI PERINTAH...
  local what="$1"; shift
  if "$@"; then ok "$what"; else bad "$what"; fi
}

# ---------- stub docker ----------
mkdir -p "$TMP/bin"
cat >"$TMP/bin/docker" <<'STUB'
#!/usr/bin/env bash
echo "$*" >>"$STUB_LOG"
args=" $* "
proj=""
prev=""
for a in "$@"; do
  [ "$prev" = "--project-directory" ] && proj="$a"
  prev="$a"
done
case "$args" in
  *" compose version "*) echo "Docker Compose version v2.stub" ;;
  *" curl -fsS http://127.0.0.1:8080/health "*)
    v="${STUB_HEALTH_VERSION:-$(awk -F= '$1=="APP_VERSION"{print $2}' "$proj/.env")}"
    printf '{"status":"ok","version":"%s","db":"ok"}\n' "$v" ;;
  *" psql "*) echo "${STUB_ACTIVE_ROOMS:-0}" ;;
  *" pg_dump "*) [ -n "${STUB_FAIL_PGDUMP:-}" ] && exit 1; echo "PGDMP-fake" ;;
  *" pg_restore "*) cat >"$STUB_LOG.restored" ;;
  *" tar czf "*) echo "fake-images" ;;
  *" tar xzf "*) cat >"$STUB_LOG.images" ;;
  *" ps -q "*) echo "stubcontainer" ;;
  *" pull"*) [ -n "${STUB_FAIL_PULL:-}" ] && exit 1; true ;;
  *) true ;;
esac
STUB
chmod +x "$TMP/bin/docker"
export PATH="$TMP/bin:$PATH" HEALTH_SLEEP=0 HEALTH_TRIES=2

# Folder instalasi tiruan seperti hasil ekstrak paket rilis.
new_install_dir() {
  local d="$TMP/$1"
  mkdir -p "$d"
  cp "$ROOT/docker-compose.yml" "$d/"
  sed "s|^BACKUP_DIR=.*|BACKUP_DIR=$d/backups|" "$ROOT/.env.example" >"$d/.env.example"
  for s in install upgrade backup restore; do cp "$SCRIPTS/$s.sh" "$d/"; done
  echo "1.0.0" >"$d/VERSION"
  : >"$d/docker.log"
  echo "$d"
}

envval() { awk -F= -v k="$2" '$1 == k { print substr($0, length(k) + 2) }' "$1/.env"; }

echo "install.sh"
D="$(new_install_dir inst)"
export STUB_LOG="$D/docker.log"
out="$(BOEMI_CRON_FILE="$D/cron" BOEMI_TEST_TZ_OFFSET=+0700 BOEMI_TEST_MEM_MB=1950 BOEMI_TEST_DISK_GB=39 \
  "$D/install.sh" --domain ujian.contoh.sch.id --email it@contoh.sch.id --tz wita --yes 2>&1)" || { echo "$out"; bad "install berjalan"; }
check "APP_ENV production" [ "$(envval "$D" APP_ENV)" = production ]
check "COOKIE_SECURE true" [ "$(envval "$D" COOKIE_SECURE)" = true ]
check "APP_VERSION dari file VERSION" [ "$(envval "$D" APP_VERSION)" = 1.0.0 ]
check "domain & email" [ "$(envval "$D" APP_DOMAIN)/$(envval "$D" ACME_EMAIL)" = "ujian.contoh.sch.id/it@contoh.sch.id" ]
check "WITA → +08:00" [ "$(envval "$D" REPORT_UTC_OFFSET)" = "+08:00" ]
check "SETUP_TOKEN 32 hex" bash -c "[[ '$(envval "$D" SETUP_TOKEN)' =~ ^[0-9a-f]{32}$ ]]"
check "IMAGE_URL_SIGNING_KEY 32 byte base64" bash -c "[ \"\$(printf %s '$(envval "$D" IMAGE_URL_SIGNING_KEY)' | base64 -d 2>/dev/null | wc -c | tr -d ' ')\" = 32 ]"
check "AI_SECRET_KEY 32 byte base64 saat instal" bash -c "[ \"\$(printf %s '$(envval "$D" AI_SECRET_KEY)' | base64 -d 2>/dev/null | wc -c | tr -d ' ')\" = 32 ]"
check "AI_SECRET_KEY berbeda dari kunci gambar" [ "$(envval "$D" AI_SECRET_KEY)" != "$(envval "$D" IMAGE_URL_SIGNING_KEY)" ]
check "AI_SECRET_KEY tidak tercetak saat instal" bash -c "! printf %s \"\$1\" | grep -qF \"\$2\"" _ "$out" "$(envval "$D" AI_SECRET_KEY)"
pw="$(envval "$D" POSTGRES_PASSWORD)"
check "POSTGRES_PASSWORD acak 48 hex" bash -c "[[ '$pw' =~ ^[0-9a-f]{48}$ ]]"
check "DATABASE_URL memakai password yang sama" [ "$(envval "$D" DATABASE_URL)" = "postgres://boemi:$pw@db:5432/boemi" ]
check ".env izin 600" [ "$(stat -c %a "$D/.env" 2>/dev/null || stat -f %Lp "$D/.env")" = 600 ]
check "tidak ada 'change-me' tersisa" bash -c "! grep -q change-me '$D/.env'"
check "token tercetak untuk operator" bash -c "printf %s \"\$1\" | grep -q '$(envval "$D" SETUP_TOKEN)'" _ "$out"
check "alamat wizard tercetak" bash -c "printf %s \"\$1\" | grep -q 'https://ujian.contoh.sch.id/setup'" _ "$out"
check "cron 01.00 WIB di server WIB" grep -q '^0 1 \* \* \* root' "$D/cron"
check "image ditarik lalu dinyalakan" bash -c "grep -q ' pull' '$STUB_LOG' && grep -q ' up -d' '$STUB_LOG'"
check "menolak bila sudah terpasang" bash -c "! '$D/install.sh' --domain a.b --email c@d --yes --skip-checks >/dev/null 2>&1"

D2="$(new_install_dir inst-utc)"
export STUB_LOG="$D2/docker.log"
BOEMI_CRON_FILE="$D2/cron" BOEMI_TEST_TZ_OFFSET=+0000 "$D2/install.sh" --domain localhost --yes --skip-checks --no-pull >/dev/null 2>&1 || bad "install localhost"
check "cron 18.00 di server UTC" grep -q '^0 18 \* \* \* root' "$D2/cron"
check "localhost boleh tanpa email, zona bawaan WIB" [ "$(envval "$D2" REPORT_UTC_OFFSET)" = "+07:00" ]
check "--no-pull tidak menarik image" bash -c "! grep -q ' pull' '$STUB_LOG'"

D3="$(new_install_dir inst-small)"
export STUB_LOG="$D3/docker.log"
check "RAM 1 GB ditolak" bash -c "! BOEMI_TEST_MEM_MB=1000 BOEMI_TEST_DISK_GB=40 '$D3/install.sh' --domain a.b --email c@d --yes --no-cron >/dev/null 2>&1"
check "zona waktu salah ditolak" bash -c "! '$D3/install.sh' --domain a.b --email c@d --tz WITX --yes --skip-checks --no-cron >/dev/null 2>&1"
check "domain dengan spasi ditolak" bash -c "! '$D3/install.sh' --domain 'a b' --email c@d --yes --skip-checks --no-cron >/dev/null 2>&1"
check "domain asli tanpa email ditolak" bash -c "! '$D3/install.sh' --domain a.b --yes --skip-checks --no-cron >/dev/null 2>&1"
check "penolakan tidak meninggalkan .env" [ ! -e "$D3/.env" ]

echo "backup.sh"
export STUB_LOG="$D/docker.log"
for _ in 1 2 3; do "$D/backup.sh" >/dev/null 2>&1 || bad "backup berjalan"; sleep 1; done
n="$(find "$D/backups" -mindepth 1 -maxdepth 1 -type d -name 'boemi-*' | wc -l | tr -d ' ')"
check "hanya 2 backup lokal tersimpan" [ "$n" = 2 ]
last="$(find "$D/backups" -mindepth 1 -maxdepth 1 -type d -name 'boemi-*' | sort | tail -n 1)"
check "isi backup lengkap" bash -c "[ -s '$last/db.dump' ] && [ -s '$last/images.tar.gz' ] && [ \"\$(cat '$last/VERSION')\" = 1.0.0 ]"
check "checksum cocok" bash -c "cd '$last' && { sha256sum -c --quiet SHA256SUMS 2>/dev/null || shasum -a 256 -c --quiet SHA256SUMS; }"
check "penanda last-success" [ -s "$D/backups/last-success" ]
check "penanda terbaca aplikasi (644), folder 711, backup 700" bash -c "[ \"\$(stat -c %a '$D/backups/last-success' 2>/dev/null || stat -f %Lp '$D/backups/last-success')\" = 644 ] && [ \"\$(stat -c %a '$D/backups' 2>/dev/null || stat -f %Lp '$D/backups')\" = 711 ] && [ \"\$(stat -c %a '$last' 2>/dev/null || stat -f %Lp '$last')\" = 700 ]"
check "--keep 1 menyisakan satu" bash -c "'$D/backup.sh' --keep 1 >/dev/null 2>&1 && [ \"\$(find '$D/backups' -mindepth 1 -maxdepth 1 -type d -name 'boemi-*' | wc -l | tr -d ' ')\" = 1 ]"
sleep 1
check "pg_dump gagal → exit bukan 0" bash -c "! STUB_FAIL_PGDUMP=1 '$D/backup.sh' >/dev/null 2>&1"
check "pg_dump gagal → last-failure, tanpa sisa .partial" bash -c "[ -s '$D/backups/last-failure' ] && ! ls -a '$D/backups' | grep -q partial"
sleep 1
check "backup berikutnya berhasil menghapus last-failure" bash -c "'$D/backup.sh' >/dev/null 2>&1 && [ ! -e '$D/backups/last-failure' ]"
sleep 1
cp "$D/.env" "$TMP/env.bak"
sed "s|^BACKUP_RCLONE_REMOTE=.*|BACKUP_RCLONE_REMOTE=x:|" "$TMP/env.bak" >"$D/.env"
out="$(PATH="$TMP/bin:/usr/bin:/bin" "$D/backup.sh" 2>&1)" && bad "remote tanpa rclone harus gagal" || true
check "remote tanpa rclone → gagal dengan pesan jelas" bash -c "printf %s \"\$1\" | grep -q 'rclone belum terpasang'" _ "$out"
cp "$TMP/env.bak" "$D/.env"

echo "upgrade.sh"
: >"$STUB_LOG"
sleep 1
before="$(find "$D/backups" -mindepth 1 -maxdepth 1 -type d -name 'boemi-*' | sort | tail -n 1)"
check "room Aktif → ditolak" bash -c "! STUB_ACTIVE_ROOMS=2 '$D/upgrade.sh' 1.1.0 >/dev/null 2>&1"
check "ditolak tanpa mengubah versi" [ "$(envval "$D" APP_VERSION)" = 1.0.0 ]
check "ditolak tanpa backup baru" [ "$(find "$D/backups" -mindepth 1 -maxdepth 1 -type d -name 'boemi-*' | sort | tail -n 1)" = "$before" ]
check "image gagal ditarik → versi dikembalikan" bash -c "! STUB_FAIL_PULL=1 '$D/upgrade.sh' 1.1.0 >/dev/null 2>&1 && [ \"\$(awk -F= '\$1==\"APP_VERSION\"{print \$2}' '$D/.env')\" = 1.0.0 ]"
sleep 1
: >"$STUB_LOG"
# Instalasi lama: .env belum punya UPDATE_CHECK_URL; paket baru membawanya.
# Instalasi sebelum S16 juga belum punya AI_SECRET_KEY.
grep -v -e '^UPDATE_CHECK_URL=' -e '^AI_' "$D/.env" >"$TMP/env.old" && cat "$TMP/env.old" >"$D/.env"
cp "$D/.env.example" "$TMP/example.bak"
sed 's|^UPDATE_CHECK_URL=.*|UPDATE_CHECK_URL=https://rilis.contoh/latest.json|' "$TMP/example.bak" >"$D/.env.example"
echo "POSTGRES_PASSWORD=jangan-ditimpa" >>"$D/.env.example"
out="$("$D/upgrade.sh" v1.1.0 2>&1)" || { echo "$out"; bad "upgrade berjalan"; }
check "APP_VERSION naik ke 1.1.0" [ "$(envval "$D" APP_VERSION)" = 1.1.0 ]
check "variabel baru dari .env.example ditambahkan" [ "$(envval "$D" UPDATE_CHECK_URL)" = https://rilis.contoh/latest.json ]
check "variabel yang sudah ada tidak ditimpa" [ "$(envval "$D" POSTGRES_PASSWORD)" != jangan-ditimpa ]
check "variabel baru ditambahkan sekali" [ "$(grep -c '^UPDATE_CHECK_URL=' "$D/.env")" = 1 ]
check ".env tetap 600 setelah upgrade" [ "$(stat -c %a "$D/.env" 2>/dev/null || stat -f %Lp "$D/.env")" = 600 ]
ai_key="$(envval "$D" AI_SECRET_KEY)"
check "AI_SECRET_KEY dibuat saat upgrade dari versi lama" bash -c "[ \"\$(printf %s '$ai_key' | base64 -d 2>/dev/null | wc -c | tr -d ' ')\" = 32 ]"
check "AI_SECRET_KEY ditulis sekali" [ "$(grep -c '^AI_SECRET_KEY=' "$D/.env")" = 1 ]
check "AI_SECRET_KEY tidak tercetak saat upgrade" bash -c "! printf %s \"\$1\" | grep -qF \"\$2\"" _ "$out" "$ai_key"
check "variabel AI lain ikut ditambahkan" [ "$(envval "$D" AI_TIMEOUT_SECONDS)/$(envval "$D" AI_MAX_CONCURRENT)/$(envval "$D" AI_FAKE_PROVIDER)" = "120/4/false" ]
cp "$TMP/example.bak" "$D/.env.example"
check "backup dibuat sebelum upgrade" bash -c "printf %s \"\$1\" | grep -q 'Backup sebelum upgrade:'" _ "$out"
check "urutan: backup sebelum pull" bash -c "awk '/pg_dump/{d=NR} / pull/{p=NR} END{exit !(d && p && d < p)}' '$STUB_LOG'"
sleep 1
out="$(STUB_ACTIVE_ROOMS=1 STUB_HEALTH_VERSION=1.1.0 "$D/upgrade.sh" 1.2.0 --force 2>&1)" && bad "versi tidak sehat harus gagal" || true
check "--force melewati room Aktif" bash -c "printf %s \"\$1\" | grep -q 'upgrade dipaksa'" _ "$out"
check "gagal sehat → perintah rollback tercetak" bash -c "printf %s \"\$1\" | grep -q 'restore.sh .* --version 1.1.0'" _ "$out"
check "AI_SECRET_KEY tidak berubah di upgrade kedua" [ "$(envval "$D" AI_SECRET_KEY)" = "$ai_key" ]
# Baris ada tetapi kosong (mis. disalin dari .env.example): diisi, tetap satu baris.
grep -v '^AI_SECRET_KEY=' "$D/.env" >"$TMP/env.empty" && cat "$TMP/env.empty" >"$D/.env" && echo "AI_SECRET_KEY=" >>"$D/.env"
sleep 1
"$D/upgrade.sh" 1.2.0 --force >/dev/null 2>&1 || true
check "AI_SECRET_KEY kosong diisi saat upgrade" bash -c "[ \"\$(printf %s '$(envval "$D" AI_SECRET_KEY)' | base64 -d 2>/dev/null | wc -c | tr -d ' ')\" = 32 ]"
check "AI_SECRET_KEY tetap satu baris" [ "$(grep -c '^AI_SECRET_KEY=' "$D/.env")" = 1 ]

# Instalasi bernama lama (Quiziz <= 1.3.x): ditolak sebelum backup atau perubahan apa pun.
cp "$D/.env" "$TMP/env.before-legacy"
sed 's|^DATABASE_URL=.*|DATABASE_URL=postgres://quiziz:rahasia@db:5432/quiziz|' "$TMP/env.before-legacy" >"$D/.env"
: >"$STUB_LOG"
out="$("$D/upgrade.sh" 1.3.0 2>&1)" && bad "instalasi bernama lama harus ditolak" || true
check "instalasi Quiziz lama → ditolak dengan rujukan 9.1" bash -c "printf %s \"\$1\" | grep -q 'bagian 9.1'" _ "$out"
check "ditolak tanpa menyentuh docker" [ ! -s "$STUB_LOG" ]
cat "$TMP/env.before-legacy" >"$D/.env"

echo "restore.sh"
: >"$STUB_LOG"
last="$(find "$D/backups" -mindepth 1 -maxdepth 1 -type d -name 'boemi-*' | sort | tail -n 1)"
check "tanpa konfirmasi → batal" bash -c "! echo tidak | '$D/restore.sh' '$last' >/dev/null 2>&1"
check "batal tidak menyentuh database" bash -c "! grep -q dropdb '$STUB_LOG'"
"$D/restore.sh" "$last" --version 1.0.0 --no-pull --yes >/dev/null 2>&1 || bad "restore berjalan"
check "dropdb → createdb → pg_restore berurutan" bash -c "awk '/dropdb/{a=NR} /createdb/{b=NR} /pg_restore/{c=NR} END{exit !(a && b && c && a < b && b < c)}' '$STUB_LOG'"
check "aplikasi dihentikan sebelum dropdb" bash -c "awk '/stop web app/{s=NR} /dropdb/{d=NR} END{exit !(s && d && s < d)}' '$STUB_LOG'"
check "isi db.dump dikirim ke pg_restore" cmp -s "$STUB_LOG.restored" "$last/db.dump"
check "isi gambar dikirim ke volume" cmp -s "$STUB_LOG.images" "$last/images.tar.gz"
check "--version mengembalikan APP_VERSION" [ "$(envval "$D" APP_VERSION)" = 1.0.0 ]
echo "rusak" >>"$last/db.dump"
check "checksum rusak → ditolak" bash -c "! '$D/restore.sh' '$last' --yes >/dev/null 2>&1"

echo "mirror-public.sh"
# Repo sumber tiruan: skrip membaca HEAD repo tempat ia berada.
SRC="$TMP/mirror-src" PUB="$TMP/mirror-pub"
mkdir -p "$SRC/infra/scripts" "$SRC/.github" "$SRC/docs/uji" "$SRC/.claude" "$PUB"
cp "$SCRIPTS/mirror-public.sh" "$SRC/infra/scripts/"
printf '# komentar\n\n.claude\ndocs/uji\n' >"$SRC/.github/mirror-exclude"
echo "lisensi" >"$SRC/LICENSE"; echo "publik" >"$SRC/README.md"
echo "internal" >"$SRC/docs/uji/bukti.txt"; echo "{}" >"$SRC/.claude/launch.json"
echo "tidak dilacak" >"$SRC/catatan-lokal.txt"
mgit() { git -c user.name=tes -c user.email=tes@contoh.invalid -c init.defaultBranch=main "$@"; }
mgit -C "$SRC" init -q && mgit -C "$SRC" add LICENSE README.md docs .claude .github infra && mgit -C "$SRC" commit -q -m sumber
mgit -C "$PUB" init -q && git -C "$PUB" config user.name tes && git -C "$PUB" config user.email tes@contoh.invalid
echo "usang" >"$PUB/file-lama.txt"
MIRROR="$SRC/infra/scripts/mirror-public.sh"
"$MIRROR" v9.9.9 --dest "$PUB" >/dev/null 2>&1 || bad "mirror berjalan"
check "file publik tersalin" [ -f "$PUB/README.md" ]
check "path pengecualian tidak ikut" bash -c "[ ! -e '$PUB/docs/uji' ] && [ ! -e '$PUB/.claude' ]"
check "file yang tidak dilacak tidak ikut" [ ! -e "$PUB/catatan-lokal.txt" ]
check "isi lama repo publik dibuang" [ ! -e "$PUB/file-lama.txt" ]
check "satu commit + tag" bash -c "[ \"\$(git -C '$PUB' rev-list --count main)\" = 1 ] && git -C '$PUB' rev-parse -q --verify refs/tags/v9.9.9 >/dev/null"
check "work tree publik bersih" bash -c "[ -z \"\$(git -C '$PUB' status --porcelain)\" ]"
check "tag yang sudah ada → ditolak" bash -c "! '$MIRROR' v9.9.9 --dest '$PUB' >/dev/null 2>&1"
check "tag bukan vX.Y.Z → ditolak" bash -c "! '$MIRROR' rilis-1 --dest '$PUB' >/dev/null 2>&1"
# --push: main dan tag dikirim sebagai dua push terpisah ke origin.
ORIGIN="$TMP/mirror-origin.git" PUB2="$TMP/mirror-pub2"
mgit init -q --bare "$ORIGIN"
cat >"$ORIGIN/hooks/pre-receive" <<'HOOK'
#!/usr/bin/env bash
refs=""
while read -r _ _ ref; do refs="$refs $ref"; done
echo "$refs" >>"$(dirname "$0")/../pushes.log"
HOOK
chmod +x "$ORIGIN/hooks/pre-receive"
mgit clone -q "$ORIGIN" "$PUB2" 2>/dev/null
git -C "$PUB2" config user.name tes && git -C "$PUB2" config user.email tes@contoh.invalid
"$MIRROR" v9.9.9 --dest "$PUB2" --push >/dev/null 2>&1 || bad "mirror --push berjalan"
check "--push mengirim main" bash -c "git -C '$ORIGIN' rev-parse -q --verify refs/heads/main >/dev/null"
check "--push mengirim tag" bash -c "git -C '$ORIGIN' rev-parse -q --verify refs/tags/v9.9.9 >/dev/null"
check "main dan tag dalam dua push terpisah" bash -c "[ \"\$(wc -l <'$ORIGIN/pushes.log' | tr -d ' ')\" = 2 ] && sed -n 1p '$ORIGIN/pushes.log' | grep -qx ' refs/heads/main' && sed -n 2p '$ORIGIN/pushes.log' | grep -qx ' refs/tags/v9.9.9'"

echo "RAHASIA=1" >"$SRC/.env" && mgit -C "$SRC" add -f .env && mgit -C "$SRC" commit -q -m bocor
check "file .env di snapshot → ditolak" bash -c "! '$MIRROR' v9.9.10 --dest '$PUB' >/dev/null 2>&1"
check "penolakan tidak mengubah repo publik" bash -c "[ -f '$PUB/README.md' ] && [ \"\$(git -C '$PUB' rev-list --count main)\" = 1 ]"

echo
printf '%d lulus, %d gagal\n' "$PASS" "$FAIL"
[ "$FAIL" -eq 0 ]
