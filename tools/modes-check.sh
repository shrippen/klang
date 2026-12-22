#!/usr/bin/env bash
# Opens the player and every mode of crates/ui/qml/modes/modes.yaml in the demo build on an invisible X server
# (tools/headless.sh) and fails, naming each mode that does not load or takes no screenshot.
#
#   tools/modes-check.sh [mode ...]
#
# Needs the release demo build: cargo build --release -p klang-ui -p klang-daemon --features demo
set -uo pipefail
cd "$(dirname "$0")/.."

WAIT_MS=1500
LIMIT_S=60

TARGET="${CARGO_TARGET_DIR:-target}"
APP="$TARGET/release/klang-ui"
if [ ! -x "$TARGET/release/klangd" ]; then
    echo "no $TARGET/release/klangd: build the release demo of both first" >&2
    exit 1
fi
WORK="${HOME}/.cache/claude/klang-modes-check"
mkdir -p "$WORK"

MODES=("$@")
if [ ${#MODES[@]} -eq 0 ]; then
    # The player, then the ids in crates/ui/qml/modes/modes.yaml (helper files of a mode are no modes).
    mapfile -t MODES < <(echo jetzt; sed -n 's/^- {id: \([a-z]*\),.*/\1/p' crates/ui/qml/modes/modes.yaml)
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
    # A window without its service still draws its pages.
    if [ "$code" -eq 0 ] && [ -s "$shot" ] && ! grep -q 'no service:' "$log"; then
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
