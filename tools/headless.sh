#!/usr/bin/env bash
# Runs a command on its own invisible X server (Xvfb) with Mesa's software OpenGL, so
# shaders render as on a desktop while no window shows on the owner's screen.
#
#   tools/headless.sh target/release/klang-ui --demo --mode wetter --shot out.png
#
# KLANG_RHI=vulkan draws with Mesa's software Vulkan instead: the 3D ride of Linie.
set -euo pipefail

unset WAYLAND_DISPLAY
export QT_QPA_PLATFORM=xcb
export LIBGL_ALWAYS_SOFTWARE=1
export QSG_RHI_BACKEND="${KLANG_RHI:-opengl}"
# Steam Audio's library, fetched by the build of the binary's profile: cargo finds it on
# its own, a binary started directly does not.
# The newest, should an update have left an older one beside it. KLANG_APP: the binary,
# where the command is a script that starts it.
lib=$(find "$(dirname "${KLANG_APP:-$1}")/build" -path '*audionimbus-sys*/out/lib/libphonon.so' -printf '%T@ %p\n' 2>/dev/null |
    sort -n | tail -1 | cut -d' ' -f2- || true)
if [ -n "$lib" ]; then
    export LD_LIBRARY_PATH="$(dirname "$lib")${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
fi
# The owner must not hear test runs.
export KLANG_DEVICE="${KLANG_DEVICE:-alsa:null}"
# Nor leave a klangd that plays for ever: killed or not, it ends with its window.
export KLANG_LINGER_S="${KLANG_LINGER_S:-0}"
# Nor find them in the panel, or have the media keys reach them.
export DBUS_SESSION_BUS_ADDRESS="${KLANG_BUS:-disabled:}"
# Nor find their last mode or a mode's state changed by one: test runs keep their own
# settings and cache unless the caller chose others.
runs="${HOME}/.cache/claude/klang-headless"
export XDG_CONFIG_HOME="${XDG_CONFIG_HOME:-$runs/config}"
export XDG_CACHE_HOME="${XDG_CACHE_HOME:-$runs/cache}"
export XDG_DATA_HOME="${XDG_DATA_HOME:-$runs/data}"
# A socket of this run's own, whatever the caller has set: a test run must not reach the
# owner's running klang, nor be reached by it. mktemp makes the folder for the user alone.
mkdir -p "$runs"
own=$(mktemp -d "$runs/run.XXXXXX")
trap 'rm -rf "$own"' EXIT
# bash runs the line above only at an exit of its own, not when `timeout` ends it.
trap 'exit 143' TERM
export KLANG_SOCKET="$own/klang.sock"

# Not `exec`: the folder goes afterwards; the exit code stays the command's.
xvfb-run --auto-servernum --server-args="-screen 0 ${KLANG_SCREEN:-1920x1200x24}" "$@"
