#!/usr/bin/env bash
# Builds the trial and measures each way with both scenes, a bit over a minute. Prints YAML.
#
#   ./run.sh                  # invisible, software Vulkan: does it work at all (linked does not)
#   ./run.sh screen           # in a visible window on this machine's own card: the numbers that count
#
# TRIAL_WIDTH, TRIAL_HEIGHT, TRIAL_SECONDS and TRIAL_VSYNC=1 change a run.
set -euo pipefail
cd "$(dirname "$0")"

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/claude/klang-bild-aus-rust}"
export TRIAL_WIDTH="${TRIAL_WIDTH:-2560}" TRIAL_HEIGHT="${TRIAL_HEIGHT:-1440}" TRIAL_SECONDS="${TRIAL_SECONDS:-12}"
cargo build --release --quiet

show=()
if [ "${1:-}" != screen ]; then
    unset WAYLAND_DISPLAY
    export QT_QPA_PLATFORM=xcb LIBGL_ALWAYS_SOFTWARE=1
    export VK_LOADER_DRIVERS_SELECT="*lvp*"
    show=(xvfb-run --auto-servernum --server-args="-screen 0 ${TRIAL_WIDTH}x${TRIAL_HEIGHT}x24")
fi

# Without a card only linked may fail (it cannot share semaphores there).
failed() {
    echo "failed: $2"
    if [ "$1" != linked ] || [ ${#show[@]} -eq 0 ]; then
        exit "$2"
    fi
}

for way in shared linked copied; do
    # Linked and copied keep the OpenGL klang uses today.
    backend=vulkan
    if [ "$way" != shared ]; then
        backend=opengl
    fi
    for scene in triangle room; do
        echo "--- # $way, $scene, ${TRIAL_WIDTH}x${TRIAL_HEIGHT}"
        QSG_RHI_BACKEND=$backend TRIAL_WAY=$way TRIAL_SCENE=$scene \
            "${show[@]}" "$CARGO_TARGET_DIR/release/bild-aus-rust" || failed "$way" $?
    done
done
