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
same PKGBUILD "$(sed -n 's/^pkgver=//p' packaging/arch/PKGBUILD)"
same metainfo "$(sed -n 's/.*<release version="\([^"]*\)".*/\1/p' packaging/org.shrippen.klang.metainfo.xml | head -1)"
exit "$code"
