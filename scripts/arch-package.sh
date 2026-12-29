#!/usr/bin/env bash
# Lays out what makepkg needs in an empty folder: PKGBUILD and this commit's source.
#   scripts/arch-package.sh <folder>; cd <folder>; makepkg
# With the source beside it, makepkg downloads none: a commit without a tag builds too.
set -euo pipefail
cd "$(dirname "$0")/.."
dir="${1:?folder}"
version=$(sed -n 's/^pkgver=//p' packaging/arch/PKGBUILD)

mkdir -p "$dir"
cp packaging/arch/PKGBUILD "$dir/"
git archive --prefix="klang-$version/" -o "$dir/klang-$version.tar.gz" HEAD
