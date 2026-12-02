#!/usr/bin/env bash
# Menyalin satu rilis ke repo publik sebagai SATU commit + tag (ADR-24).
# Repo publik hanya menerima snapshot: riwayat commit repo utama tidak ikut,
# dan path di .github/mirror-exclude dibuang.
#
#   infra/scripts/mirror-public.sh v1.4.0 --dest /path/ke/clone-repo-publik [--push]
#
# --dest   work tree git repo publik (boleh repo kosong). Isinya DIGANTI
#          seluruhnya dengan snapshot HEAD repo ini; folder .git dibiarkan.
# --push   push branch main + tag ke origin milik --dest. Tanpa ini hanya
#          commit dan tag lokal (untuk diperiksa dulu).
#
# Dijalankan job CI `mirror` saat tag rilis; bisa dijalankan manual.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
TAG="" DEST="" PUSH="" EXCLUDE="$ROOT/.github/mirror-exclude"

die() { printf 'mirror-public: %s\n' "$1" >&2; exit 1; }

while [ $# -gt 0 ]; do
  case "$1" in
    --dest) DEST="${2:-}"; shift 2 ;;
    --exclude) EXCLUDE="${2:-}"; shift 2 ;;
    --push) PUSH=1; shift ;;
    -*) die "opsi tidak dikenal: $1" ;;
    *) [ -z "$TAG" ] || die "hanya satu tag"; TAG="$1"; shift ;;
  esac
done

[ -n "$TAG" ] && [ -n "$DEST" ] || die "pemakaian: mirror-public.sh vX.Y.Z --dest DIR [--push]"
printf '%s' "$TAG" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+$' || die "tag harus berbentuk vX.Y.Z"
[ -f "$EXCLUDE" ] || die "daftar pengecualian tidak ada: $EXCLUDE"
[ -d "$DEST/.git" ] || die "--dest bukan work tree git: $DEST"
DEST="$(cd "$DEST" && pwd)"
[ "$DEST" != "$ROOT" ] || die "--dest tidak boleh repo ini sendiri"
if git -C "$DEST" rev-parse -q --verify "refs/tags/$TAG" >/dev/null; then
  die "tag $TAG sudah ada di repo publik"
fi

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

# Hanya file yang ter-commit (HEAD); file lokal yang tidak dilacak tidak ikut.
git -C "$ROOT" archive --format=tar HEAD | tar -x -C "$STAGE"

while IFS= read -r path || [ -n "$path" ]; do
  case "$path" in
    '' | '#'*) continue ;;
    /* | *..* | *'*'*) die "path pengecualian tidak valid: $path" ;;
  esac
  rm -rf "${STAGE:?}/$path"
done <"$EXCLUDE"

# Pagar terakhir: file rahasia tidak boleh pernah sampai ke repo publik.
leaks="$(find "$STAGE" \( -name '.env' -o -name '.env.*' -o -name '*.pem' -o -name '*.key' \
  -o -name 'id_rsa*' -o -name 'id_ed25519*' \) ! -name '.env.example' -print)"
[ -z "$leaks" ] || die "file rahasia di snapshot, batal: $leaks"
[ -f "$STAGE/LICENSE" ] || die "LICENSE tidak ada di snapshot"

find "$DEST" -mindepth 1 -maxdepth 1 ! -name .git -exec rm -rf {} +
cp -R "$STAGE/." "$DEST/"

git -C "$DEST" checkout -q -B main
git -C "$DEST" add -A
git -C "$DEST" commit -q --allow-empty -m "Boemi LMS $TAG"
git -C "$DEST" tag "$TAG"
printf 'mirror-public: commit + tag %s dibuat di %s\n' "$TAG" "$DEST"

if [ -n "$PUSH" ]; then
  # Dua push terpisah: bila main dan tag dikirim dalam satu push, GitHub hanya
  # memulai run CI untuk main, sehingga job rilis (yang berjalan saat tag)
  # tidak pernah jalan. Terjadi di rilis v2.0.0.
  git -C "$DEST" push origin main
  git -C "$DEST" push origin "refs/tags/$TAG"
  printf 'mirror-public: main + %s di-push\n' "$TAG"
fi
