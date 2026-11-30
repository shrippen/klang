#!/usr/bin/env bash
# Runs a command on its own invisible X server (Xvfb) with Mesa's software OpenGL, so
# shaders render as on a desktop while no window shows on the owner's screen.
#
#   tools/headless.sh target/release/klang-ui --demo --mode wetter --shot out.png
set -euo pipefail

unset WAYLAND_DISPLAY
export QT_QPA_PLATFORM=xcb
export LIBGL_ALWAYS_SOFTWARE=1
export QSG_RHI_BACKEND=opengl
# The owner must not hear test runs.
export KLANG_DEVICE="${KLANG_DEVICE:-alsa:null}"

exec xvfb-run --auto-servernum --server-args="-screen 0 1920x1200x24" "$@"
