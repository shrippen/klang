#!/usr/bin/env bash
# Opens the player and every mode of crates/ui/qml/modes/modes.yaml in the demo build on an invisible X server
# (tools/headless.sh) and fails, naming each mode that does not load or takes no screenshot.
# `ride` is Linie with a train under way, on Vulkan: its 3D ride must come up.
#
#   tools/modes-check.sh [mode ...]
#   tools/modes-check.sh --changed [base]   the player and the modes the diff against `base`
#                                           (origin/main) touches (tools/modes_changed.py)
#
# Needs the quick demo build: cargo build --profile quick -p klang-ui -p klang-daemon --features demo
set -uo pipefail
cd "$(dirname "$0")/.."

WAIT_MS=1500
LIMIT_S=60
# Drawn by the processor, the ride takes its time to build and draw.
RIDE_WAIT_MS=8000
RIDE_UP="linie: the ride is up"

TARGET="${CARGO_TARGET_DIR:-target}"
APP="$TARGET/quick/klang"
if [ ! -x "$TARGET/quick/klangd" ]; then
    echo "no $TARGET/quick/klangd: build the quick demo of both first" >&2
    exit 1
fi
WORK="${HOME}/.cache/claude/klang-modes-check"
mkdir -p "$WORK"

MODES=("$@")
if [ "${1:-}" = --changed ]; then
    list=$(python3 -I tools/modes_changed.py "${2:-origin/main}") || exit 1
    mapfile -t MODES <<<"$list"
    echo "changed against ${2:-origin/main}: ${MODES[*]}"
elif [ ${#MODES[@]} -eq 0 ]; then
    # The player, then the ids in crates/ui/qml/modes/modes.yaml (helper files of a mode are no
    # modes), then the ride.
    mapfile -t MODES < <(echo jetzt; sed -n 's/^- {id: \([a-z]*\),.*/\1/p' crates/ui/qml/modes/modes.yaml; echo ride)
fi

export KLANG_DEVICE=alsa:null
failed=()
for mode in "${MODES[@]}"; do
    shot="$WORK/$mode.png"
    log="$WORK/$mode.log"
    rm -f "$shot"
    page=(--mode "$mode" --wait "$WAIT_MS")
    rhi="${KLANG_RHI:-opengl}"
    expect=""
    if [ "$mode" = ride ]; then
        page=(--mode linie --act play --wait "$RIDE_WAIT_MS")
        rhi=vulkan
        expect="$RIDE_UP"
    fi
    KLANG_RHI="$rhi" DEMO_TODAY=2026-11-29 XDG_CACHE_HOME="$WORK/cache" XDG_CONFIG_HOME="$WORK/config" \
        QT_FORCE_STDERR_LOGGING=1 timeout "$LIMIT_S" tools/headless.sh "$APP" --demo \
        "${page[@]}" --shot "$shot" >"$log" 2>&1
    code=$?
    # A window without its service still draws its pages.
    if [ "$code" -eq 0 ] && [ -s "$shot" ] && ! grep -q 'no service:' "$log" && grep -q "$expect" "$log"; then
        echo "ok    $mode"
        continue
    fi
    echo "FAIL  $mode (exit $code, log $log${expect:+, expected: $expect})"
    grep -m1 -A1 'does not load' "$log" | sed 's/^/        /'
    failed+=("$mode")
done

if [ ${#failed[@]} -gt 0 ]; then
    echo "modes that do not load: ${failed[*]}" >&2
    exit 1
fi
