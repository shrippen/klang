#!/usr/bin/env bash
# Opens every mode of crates/ui/build.rs `MODES` in the demo build on an invisible X server
# (tools/headless.sh) and fails, naming each mode that does not load or takes no screenshot.
#
#   tools/modes-check.sh [mode ...]
#
# Needs the release demo build: cargo build --release -p klang-ui --features demo
set -uo pipefail
cd "$(dirname "$0")/.."

WAIT_MS=1500
LIMIT_S=60

TARGET="${CARGO_TARGET_DIR:-target}"
APP="$TARGET/release/klang-ui"
WORK="${HOME}/.cache/claude/klang-modes-check"
mkdir -p "$WORK"

MODES=("$@")
if [ ${#MODES[@]} -eq 0 ]; then
    # qml/modes/DieEine.qml -> dieeine (the id the app takes for --mode)
    # Only the MODES block: helper files of a mode sit in qml/modes/ too, but are no modes.
    mapfile -t MODES < <(sed -n '/^const MODES/,/^];/p' crates/ui/build.rs |
        grep -o 'qml/modes/[A-Za-z]*\.qml' |
        sed 's|qml/modes/||; s|\.qml||' | tr '[:upper:]' '[:lower:]')
fi

export KLANG_DEVICE=alsa:null
failed=()
for mode in "${MODES[@]}"; do
    shot="$WORK/$mode.png"
    log="$WORK/$mode.log"
    rm -f "$shot"
    DEMO_TODAY=2026-11-29 XDG_CACHE_HOME="$WORK/cache" XDG_CONFIG_HOME="$WORK/config" \
        QT_FORCE_STDERR_LOGGING=1 timeout "$LIMIT_S" tools/headless.sh "$APP" --demo \
        --mode "$mode" --wait "$WAIT_MS" --shot "$shot" >"$log" 2>&1
    code=$?
    if [ "$code" -eq 0 ] && [ -s "$shot" ]; then
        echo "ok    $mode"
        continue
    fi
    echo "FAIL  $mode (exit $code, log $log)"
    grep -m1 -A1 'does not load' "$log" | sed 's/^/        /'
    failed+=("$mode")
done

if [ ${#failed[@]} -gt 0 ]; then
    echo "modes that do not load: ${failed[*]}" >&2
    exit 1
fi
