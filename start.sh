#!/usr/bin/env bash
# Builds klang's app and its service (klangd), and starts the app, which starts the service.
#
#   ./start.sh          your library (Navidrome, AudioMuse-AI from ~/.config/klang/settings.yaml)
#   ./start.sh demo     the made-up demo library, no server needed
#   ./start.sh demo --mode feuer      further switches go to the app
#
# A klangd that still runs is replaced by the new build once no window is open.
set -euo pipefail
cd "$(dirname "$0")"

features=()
args=()
if [ "${1:-}" = "demo" ]; then
    shift
    features=(--features demo)
    args=(--demo)
else
    # Names in klang's files that changed before 0.1; stops while an old klangd runs. Whoever
    # starts klang another way calls it once before.
    python3 tools/migrate-0.1.py
fi
cargo build --release -p klang-ui -p klang-daemon "${features[@]}"

release="${CARGO_TARGET_DIR:-target}/release"
# Steam Audio's library for klangd: `cargo run` would not know it, the app does not link it.
# The newest, should an update have left an older one beside it.
lib=$(find "$release/build" -path '*audionimbus-sys*/out/lib/libphonon.so' -printf '%T@ %p\n' |
    sort -n | tail -1 | cut -d' ' -f2-)
export LD_LIBRARY_PATH="$(dirname "$lib")${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
exec "$release/klang-ui" "${args[@]}" "$@"
