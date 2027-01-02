#!/usr/bin/env bash
# Looks at the installed package: libraries found, licences there, no demo, no agents' files.
#   scripts/check-package.sh [klang|klang-bin]
set -euo pipefail
lib=/usr/lib/klang
package="${1:-klang}"
fail() { echo "$1" >&2; exit 1; }

for file in klang klangd libphonon.so; do
    [ -f "$lib/$file" ] || fail "$file is missing"
    ! ldd "$lib/$file" | grep "not found" || fail "$file misses a library"
done
[ -s "/usr/share/licenses/$package/THIRD-PARTY.txt" ] || fail "no licences of foreign code"

# Lines only a demo build holds (the feature `demo`); tests in both crates keep them in step.
! grep -aqF "klang: a demo build" "$lib/klang" || fail "klang is a demo build"
! grep -aqF "KLANG_DEMO_SPEAKER" "$lib/klangd" || fail "klangd is a demo build"

! pacman -Qlq "$package" | grep -E "agent\.md|RULES|REVIEW|RELEASE|ARCHITECTURE|AUDIT|structure" \
    || fail "a file for agents is in the package"
echo "package in order"
