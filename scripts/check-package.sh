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

# A made-up artist of the demo library (demo/world.json).
name=$(sed -n 's/.*"artist": *"\([^"]*\)".*/\1/p' "$(dirname "$0")/../demo/world.json" | head -1)
[ -n "$name" ] || fail "no name in demo/world.json to look for"
! grep -aqF "$name" "$lib"/klang{,d} || fail "the demo library ($name) is in the package"

! pacman -Qlq "$package" | grep -E "agent\.md|RULES|REVIEW|RELEASE|ARCHITECTURE|AUDIT|structure" \
    || fail "a file for agents is in the package"
echo "package in order"
