#!/usr/bin/env bash
# Closes and reopens the real demo window on an invisible X server (tools/headless.sh) and
# watches the klangd behind it: it outlives its window and ends after the linger; a click on
# its symbol in the panel opens the miniplayer. One line
# `ok` or `FAIL` per step. Needs xdotool, python-xlib, dbus-daemon, busctl and a demo build, release or debug:
#   cargo build -p klang-ui -p klang-daemon --features demo
#
#   tools/window-check.sh
set -uo pipefail
cd "$(dirname "$0")/.."

LINGER_S=20
# For klangd to end after the linger: the linger and some room.
END_S=28
WAIT_S=15
INSIDE=--inside

if [ "${1:-}" != "$INSIDE" ]; then
    TARGET="${CARGO_TARGET_DIR:-target}"
    APP="$TARGET/release/klang-ui"
    [ -x "$TARGET/release/klangd" ] || APP="$TARGET/debug/klang-ui"
    if [ ! -x "$APP" ] || [ ! -x "$(dirname "$APP")/klangd" ]; then
        echo "no klang-ui and klangd in $TARGET: build the demo of both first" >&2
        exit 1
    fi
    KLANG_APP="$APP" KLANG_LINGER_S=$LINGER_S exec tools/headless.sh tools/window-check.sh "$INSIDE"
fi

APP="$KLANG_APP"
LOG="${HOME}/.cache/claude/klang-window-check"
mkdir -p "$LOG"
failed=0

# The processes named $1 that have this run's socket: never the owner's klang.
ours() {
    local proc
    for proc in /proc/[0-9]*; do
        [ "$(cat "$proc/comm" 2>/dev/null)" = "$1" ] || continue
        grep -qzxF "KLANG_SOCKET=$KLANG_SOCKET" "$proc/environ" 2>/dev/null && echo "${proc#/proc/}"
    done
}

# A session bus of this run's own that starts no services: never the owner's.
open_bus() {
    cat >"$LOG/bus.conf" <<XML
<busconfig>
  <type>session</type>
  <listen>unix:dir=$(dirname "$KLANG_SOCKET")</listen>
  <policy context="default">
    <allow send_destination="*"/><allow receive_sender="*"/><allow own="*"/>
  </policy>
</busconfig>
XML
    : >"$LOG/bus"
    dbus-daemon --config-file="$LOG/bus.conf" --nofork --print-address >"$LOG/bus" 2>"$LOG/bus.log" &
    bus=$!
    until_true $WAIT_S test -s "$LOG/bus" || return 1
    export DBUS_SESSION_BUS_ADDRESS="$(head -1 "$LOG/bus")"
}

# Asks klang on the bus, as Plasma's media controls do.
ask() {
    busctl --address="$DBUS_SESSION_BUS_ADDRESS" call org.mpris.MediaPlayer2.klang \
        /org/mpris/MediaPlayer2 org.mpris.MediaPlayer2 "$1" >/dev/null
}

windows() { xdotool search --onlyvisible --name klang 2>/dev/null; }
minis() { xdotool search --onlyvisible --name '^klang mini$' 2>/dev/null; }
one_mini() { [ "$(count "$(minis)")" -eq 1 ]; }
no_mini() { [ -z "$(minis)" ]; }
count() { grep -c . <<<"$1"; }
one_window() { [ "$(count "$(windows)")" -eq 1 ]; }
no_window() { [ -z "$(windows)" ]; }
gone() { ! kill -0 "$1" 2>/dev/null; }
no_program() { [ -z "$(ours klang-ui)" ]; }
no_service() { [ -z "$(ours klangd)" ]; }

# Waits up to $1 seconds until the command after it succeeds.
until_true() {
    local end=$((SECONDS + $1))
    shift
    until "$@"; do
        [ "$SECONDS" -lt "$end" ] || return 1
        sleep .05
    done
}

# As the close button does: WM_DELETE_WINDOW to every window.
close_window() {
    python3 -I - $(windows) <<'PY'
import sys
from Xlib import X, display
from Xlib.protocol import event

screen = display.Display()
protocols = screen.intern_atom("WM_PROTOCOLS")
delete = screen.intern_atom("WM_DELETE_WINDOW")
for number in sys.argv[1:]:
    window = screen.create_resource_object("window", int(number))
    data = (32, [delete, X.CurrentTime, 0, 0, 0])
    message = event.ClientMessage(window=window, client_type=protocols, data=data)
    window.send_event(message, event_mask=0)
screen.sync()
PY
}

# Starts a window; its pid in $app.
open_window() {
    "$APP" --demo >"$LOG/$1.log" 2>&1 &
    app=$!
}

step() {
    local name=$1
    shift
    if "$@"; then
        echo "ok    $name"
        return
    fi
    echo "FAIL  $name (logs in $LOG)"
    failed=1
}

stays() {
    open_window first
    until_true $WAIT_S one_window || return 1
    service=$(ours klangd)
    [ "$(count "$service")" -eq 1 ] || return 1
    close_window
    until_true $WAIT_S gone "$app" || return 1
    sleep 1
    [ "$(ours klangd)" = "$service" ]
}

attaches() {
    open_window second
    until_true $WAIT_S one_window || return 1
    [ "$(ours klangd)" = "$service" ]
}

reopens() {
    local before=$app
    close_window
    until_true $WAIT_S no_window || return 1
    open_window third
    until_true $WAIT_S gone "$before" || return 1
    until_true $WAIT_S one_window || return 1
    sleep 1
    one_window && ! gone "$app" && [ "$(count "$(ours klangd)")" -eq 1 ]
}

turns_away() {
    timeout $WAIT_S "$APP" --demo >"$LOG/further.log" 2>&1 || return 1
    one_window && ! gone "$app"
}

ends() {
    close_window
    until_true $WAIT_S gone "$app" || return 1
    until_true $END_S no_service
}

raises() {
    open_window fourth
    until_true $WAIT_S one_window || return 1
    close_window
    until_true $WAIT_S gone "$app" || return 1
    until_true $WAIT_S no_window && ask Raise || return 1
    until_true $WAIT_S one_window
}

# A click on klang's symbol in the panel. No panel runs here, so it is found by its name.
click() {
    busctl --address="$DBUS_SESSION_BUS_ADDRESS" call \
        "org.kde.StatusNotifierItem-$(ours klangd)-1" /StatusNotifierItem \
        org.kde.StatusNotifierItem Activate ii 0 0 >/dev/null
}

# A click opens the miniplayer, a second one closes it.
clicks() {
    close_window
    # Until then the click would go to the window that closes.
    until_true $WAIT_S no_program && click || return 1
    until_true $WAIT_S one_mini && one_window || return 1
    click || return 1
    until_true $WAIT_S no_program && no_window
}

# "Open window" in the symbol's menu, found by its label.
open_entry() {
    local item="org.kde.StatusNotifierItem-$(ours klangd)-1" id
    id=$(busctl --address="$DBUS_SESSION_BUS_ADDRESS" --json=short call -- "$item" /MenuBar \
        com.canonical.dbusmenu GetLayout iias 0 -1 0 | python3 -I -c '
import json, sys

_, root = json.load(sys.stdin)["data"]
for child in root[2]:
    number, properties, _ = child["data"]
    if properties.get("label", {}).get("data") in ("Open window", "Fenster öffnen"):
        print(number)
') && [ -n "$id" ] || return 1
    busctl --address="$DBUS_SESSION_BUS_ADDRESS" call "$item" /MenuBar \
        com.canonical.dbusmenu Event isvu "$id" clicked i 0 0 >/dev/null
}

# The same program turns into the big window.
grows() {
    click && until_true $WAIT_S one_mini || return 1
    local program
    program=$(ours klang-ui)
    open_entry || return 1
    until_true $WAIT_S no_mini && until_true $WAIT_S one_window || return 1
    sleep 1
    one_window && no_mini && [ "$(ours klang-ui)" = "$program" ]
}

quits() {
    ask Quit || return 1
    until_true $WAIT_S no_window && until_true $WAIT_S no_service
}

# What a failed step left running: only this run's.
tidy() {
    local left
    left="$(ours klang-ui) $(ours klangd)"
    [ -z "${left// /}" ] || kill $left 2>/dev/null
    [ -z "$bus" ] || kill "$bus" 2>/dev/null
}
trap tidy EXIT

app=
service=
bus=
step "a bus of its own" open_bus
step "klangd stays when its window is closed" stays
step "a window opened again attaches to it" attaches
step "closed and started at once: one window, one klangd" reopens
step "a further klang ends, one window stays" turns_away
step "klangd ends by itself after the silence" ends
step "Raise on the bus opens a window" raises
step "a click on the panel symbol opens the miniplayer, a second closes it" clicks
step "the symbol's menu turns the miniplayer into the big window" grows
step "Quit on the bus ends window and klangd" quits
exit $failed
