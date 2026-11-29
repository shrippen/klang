#!/usr/bin/env bash
# Builds and starts klang's app.
#
#   ./start.sh          your library (Navidrome, AudioMuse-AI from ~/.config/klang/settings.yaml)
#   ./start.sh demo     the made-up demo library, no server needed
#   ./start.sh demo --mode feuer      further switches go to the app
set -euo pipefail
cd "$(dirname "$0")"

if [ "${1:-}" = "demo" ]; then
    shift
    exec cargo run --release -p klang-ui --features demo -- --demo "$@"
fi
exec cargo run --release -p klang-ui -- "$@"
