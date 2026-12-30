#!/usr/bin/env bash
# Lays out what makepkg needs in an empty folder: PKGBUILD and this commit's source.
#   scripts/arch-package.sh <folder>; cd <folder>; makepkg
# With the source beside it, makepkg downloads none: a commit without a tag builds too. Its sum
# is not the tag's, so the copy checks none.
set -euo pipefail
cd "$(dirname "$0")/.."
dir="${1:?folder}"
version=$(sed -n 's/^pkgver=//p' packaging/arch/PKGBUILD)

mkdir -p "$dir"
sed "s/^sha256sums=.*/sha256sums=('SKIP')/" packaging/arch/PKGBUILD > "$dir/PKGBUILD"
git archive --prefix="klang-$version/" -o "$dir/klang-$version.tar.gz" HEAD
