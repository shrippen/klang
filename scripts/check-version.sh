#!/usr/bin/env bash
# Ends with 1 unless every place that names klang's version names this one.
#   scripts/check-version.sh 0.1.0
set -euo pipefail
cd "$(dirname "$0")/.."
version="${1:?version}"
code=0

# <what> <the version it names>
same() {
    [ "$2" = "$version" ] || { echo "$1 is at '$2', not $version" >&2; code=1; }
}

for crate in crates/{ui,daemon}/Cargo.toml; do
    same "$crate" "$(sed -n 's/^version = "\(.*\)"/\1/p' "$crate")"
done
for pkgbuild in packaging/{arch,aur-bin}/PKGBUILD; do
    same "$pkgbuild" "$(sed -n 's/^pkgver=//p' "$pkgbuild")"
done
same metainfo "$(sed -n 's/.*<release version="\([^"]*\)".*/\1/p' packaging/org.shrippen.klang.metainfo.xml | head -1)"
same 'the footer of docs/index.html' "$(sed -n 's/.*foot-meta.*>v\([0-9.]*\)<.*/\1/p' docs/index.html)"
# The commands that install it: each version they name.
for page in README.md docs/index.html; do
    for named in $(grep -oE 'releases/(download|tag)/v[0-9.]+[0-9]|klang-[0-9.]+[0-9]-1-x86_64' "$page" |
        sed -E 's/.*v([0-9.]+)$/\1/; s/^klang-([0-9.]+)-1-x86_64$/\1/' | sort -u); do
        same "$page" "$named"
    done
done
exit "$code"
