#!/usr/bin/env bash
# Measures the player and every mode in the demo build on an invisible X server (tools/headless.sh):
# frames per second, the longest frame, and the CPU use of app and klangd while it runs.
#
#   tools/perf.sh [seconds per mode] [mode ...]
#   e.g. tools/perf.sh 10 wetter feuer
#
# Needs the release demo build: cargo build --release -p klang-ui -p klang-daemon --features demo
set -euo pipefail
cd "$(dirname "$0")/.."

SECONDS_PER_MODE="${1:-10}"
shift || true
MODES=("$@")
if [ ${#MODES[@]} -eq 0 ]; then
    # The player, then the ids in crates/ui/qml/modes/modes.yaml, in its order.
    mapfile -t MODES < <(echo jetzt; sed -n 's/^- {id: \([a-z]*\),.*/\1/p' crates/ui/qml/modes/modes.yaml)
fi

TARGET="${CARGO_TARGET_DIR:-target}"
APP="$TARGET/release/klang-ui"
if [ ! -x "$TARGET/release/klangd" ]; then
    echo "no $TARGET/release/klangd: build the release demo of both first" >&2
    exit 1
fi
WORK="${HOME}/.cache/claude/klang-perf"
mkdir -p "$WORK"
TICKS=$(getconf CLK_TCK)

# CPU ticks of a process's threads, without cpal's output loop: on the silent ALSA device
# `null` (no sound card to wait for) that loop spins at full speed; on real hardware it
# waits for the card. Field 2 of a task's stat is its name in parentheses.
app_ticks() {
    local total=0
    for stat in /proc/"$1"/task/*/stat; do
        read -r line <"$stat" || continue
        case "$line" in
            *"(cpal_alsa_out"*) continue ;;
        esac
        rest=${line#*) }
        set -- $rest
        total=$((total + ${12} + ${13}))
    done
    echo "$total"
}

# Of the app and the klangd it started (found as its child, not by name alone).
both_ticks() {
    local total service
    total=$(app_ticks "$1")
    service=$(pgrep -P "$1" -x klangd || true)
    if [ -n "$service" ]; then
        total=$((total + $(app_ticks "$service")))
    fi
    echo "$total"
}

printf '%-10s %6s %9s %7s\n' mode fps worst-ms cpu-%  # cpu: one core = 100
for mode in "${MODES[@]}"; do
    log="$WORK/$mode.log"
    DEMO_TODAY=2026-11-29 XDG_CACHE_HOME="$WORK/cache" XDG_CONFIG_HOME="$WORK/config" \
        QT_FORCE_STDERR_LOGGING=1 tools/headless.sh "$APP" --demo --mode "$mode" \
        --width 1280 --height 800 --perf "$SECONDS_PER_MODE" >"$log" 2>&1 &
    runner=$!

    # The app's own process (not the xvfb-run wrapper); it may take a while to start.
    pid=""
    for _ in $(seq 1 60); do
        pid=$(pgrep -n -f "^$APP --demo --mode $mode" || true)
        if [ -n "$pid" ]; then
            break
        fi
        sleep 0.5
    done

    # CPU over the measured window, after the app's 3 s settle.
    sleep 3
    start=0
    if [ -n "$pid" ] && [ -e "/proc/$pid/stat" ]; then
        start=$(both_ticks "$pid")
    fi
    sleep "$SECONDS_PER_MODE"
    end=$start
    if [ -n "$pid" ] && [ -e "/proc/$pid/stat" ]; then
        end=$(both_ticks "$pid")
    fi
    wait "$runner" || true

    cpu=$(( (end - start) * 100 / TICKS / SECONDS_PER_MODE ))
    line=$(grep -o 'perf: .*' "$log" | tail -1)
    fps=$(sed -n 's/.*fps=\([0-9.]*\).*/\1/p' <<<"$line")
    worst=$(sed -n 's/.*worst-ms=\([0-9]*\).*/\1/p' <<<"$line")
    printf '%-10s %6s %9s %7s\n' "$mode" "${fps:-?}" "${worst:-?}" "$cpu"
done
