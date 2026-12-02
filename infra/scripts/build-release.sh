#!/usr/bin/env bash
# build-release.sh — rakit paket rilis boemi-vX.Y.Z.zip (docs/TRD.md 9, ADR-09).
# Bukan bagian paket; dijalankan CI saat tag vX.Y.Z (atau `make release-package`).
#
#   infra/scripts/build-release.sh v1.0.0 --org nama-org [--repo org/boemi]
#                                  [--update-url URL] [--out dist]
#
# Hasil di --out (bawaan dist/):
#   boemi-vX.Y.Z.zip            docker-compose.yml, .env.example, Caddyfile,
#                                install.sh, upgrade.sh, backup.sh, restore.sh,
#                                docs/INSTALL.md, VERSION
#   boemi-vX.Y.Z-source.tar.gz  arsip source code (git archive HEAD)
#   latest.json                  manifest cek versi baru (ADR-09), diunggah ke
#                                GitHub Release; dibaca lewat UPDATE_CHECK_URL
#   SHA256SUMS
#
# UPDATE_CHECK_URL di .env.example paket bawaannya
# https://github.com/<repo>/releases/latest/download/latest.json (repo harus
# publik atau ganti dengan --update-url ke kanal rilis publik lain).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
TAG="" ORG="${BOEMI_ORG:-}" OUT="$ROOT/dist"
REPO="${GITHUB_REPOSITORY:-}" UPDATE_URL=""

die() { printf 'GAGAL: %s\n' "$*" >&2; exit 1; }

while [ $# -gt 0 ]; do
  case "$1" in
    --org) ORG="${2:-}"; shift 2 ;;
    --out) OUT="${2:-}"; shift 2 ;;
    --repo) REPO="${2:-}"; shift 2 ;;
    --update-url) UPDATE_URL="${2:-}"; shift 2 ;;
    -h|--help) sed -n '2,20p' "$0"; exit 0 ;;
    -*) die "opsi tidak dikenal: $1" ;;
    *) TAG="$1"; shift ;;
  esac
done
[ -n "$TAG" ] || die "pemakaian: build-release.sh vX.Y.Z --org ORG"
VERSION="${TAG#v}"
printf '%s' "$VERSION" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+([-.][0-9A-Za-z.-]+)?$' || die "versi bukan SemVer: $TAG"
[ -n "$ORG" ] || die "--org wajib (pemilik image di ghcr.io, huruf kecil)"
ORG="$(printf '%s' "$ORG" | tr '[:upper:]' '[:lower:]')"
[ -n "$REPO" ] || REPO="$ORG/boemi"
[ -n "$UPDATE_URL" ] || UPDATE_URL="https://github.com/$REPO/releases/latest/download/latest.json"
case "$UPDATE_URL" in https://*) ;; *) die "--update-url harus https://" ;; esac
command -v zip >/dev/null 2>&1 || die "perintah zip tidak ada"

NAME="boemi-v$VERSION"
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
PKG="$STAGE/$NAME"
mkdir -p "$PKG/docs"

# docker-compose.yml: nama image ghcr.io/<org>/… dan Caddyfile paket dipasang
# ke container web supaya operator bisa menyesuaikannya tanpa build ulang.
sed -e "s|ghcr.io/ORG/|ghcr.io/$ORG/|g" \
    -e 's|volumes: \[caddy_data:/data\]|volumes: [caddy_data:/data, ./Caddyfile:/etc/caddy/Caddyfile:ro]|' \
    "$ROOT/docker-compose.yml" >"$PKG/docker-compose.yml"
grep -q "ghcr.io/$ORG/boemi-api" "$PKG/docker-compose.yml" || die "penggantian nama image gagal"
grep -q './Caddyfile:/etc/caddy/Caddyfile:ro' "$PKG/docker-compose.yml" || die "mount Caddyfile gagal"

sed -e "s|^APP_VERSION=latest |APP_VERSION=$VERSION |" \
    -e "s|^UPDATE_CHECK_URL=\$|UPDATE_CHECK_URL=$UPDATE_URL|" \
    "$ROOT/.env.example" >"$PKG/.env.example"
grep -q "^APP_VERSION=$VERSION " "$PKG/.env.example" || die "APP_VERSION di .env.example tidak terganti"
grep -qx "UPDATE_CHECK_URL=$UPDATE_URL" "$PKG/.env.example" || die "UPDATE_CHECK_URL di .env.example tidak terganti"
cp "$ROOT/infra/Caddyfile" "$PKG/Caddyfile"
for s in install upgrade backup restore; do
  cp "$ROOT/infra/scripts/$s.sh" "$PKG/$s.sh"
  chmod 755 "$PKG/$s.sh"
done
cp "$ROOT/infra/docs/INSTALL.md" "$PKG/docs/INSTALL.md"
printf '%s\n' "$VERSION" >"$PKG/VERSION"

rm -f "$OUT/$NAME.zip" "$OUT/$NAME-source.tar.gz" "$OUT/latest.json"
(cd "$STAGE" && zip -qr -X "$OUT/$NAME.zip" "$NAME")
git -C "$ROOT" archive --format=tar.gz --prefix="$NAME-source/" -o "$OUT/$NAME-source.tar.gz" HEAD

# Manifest kanal rilis: hanya versi + tautan, tanpa data sekolah apa pun.
printf '{"latest_version":"%s","release_url":"https://github.com/%s/releases/tag/v%s","released_at":"%s"}\n' \
  "$VERSION" "$REPO" "$VERSION" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" >"$OUT/latest.json"

cd "$OUT"
if command -v sha256sum >/dev/null 2>&1; then sha256sum "$NAME.zip" "$NAME-source.tar.gz" latest.json >SHA256SUMS
else shasum -a 256 "$NAME.zip" "$NAME-source.tar.gz" latest.json >SHA256SUMS; fi
printf 'Paket rilis siap:\n'
ls -l "$OUT/$NAME.zip" "$OUT/$NAME-source.tar.gz" "$OUT/latest.json" "$OUT/SHA256SUMS"
