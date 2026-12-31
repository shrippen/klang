#!/usr/bin/env bash
# Is this Steam Audio's library as we know it? A crate's build script fetches it unchecked.
#
#   scripts/check-phonon.sh <libphonon.so>
#
# packaging/libphonon.sha256 is of the library in steamaudio_4.8.1.zip (sha256 4a0aa5ec..., as
# its release on GitHub names it). A new version of the crate audionimbus needs a new sum.
set -euo pipefail

sum=$(<"$(dirname "$0")/../packaging/libphonon.sha256")
echo "$sum  $1" | sha256sum --check --quiet - && exit 0
echo "Not the Steam Audio library klang knows: $1" >&2
exit 1
