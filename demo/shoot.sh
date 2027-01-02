#!/usr/bin/env bash
# The pictures no switch of klang takes: a song plays, or a station is chosen first. Clicks and
# types on the invisible screen of `tools/headless.sh`, in a window of 1440x900.
#
#   demo/shoot.sh start|now|mini|globe|headphones|diary|running OUT.png
#   with DEMO_LANG de or en (needs a demo build)
#   KLANG_DEMO_SPEAKER: the made-up device the window names
set -euo pipefail
cd "$(dirname "$0")/.."

export KLANG_APP="${CARGO_TARGET_DIR:-$PWD/target}/release/klang"
if [ "${1:-}" != inside ]; then
    # The globe is drawn on Vulkan only. The rest sounds on for the miniplayer without a window.
    [ "$1" = globe ] && export KLANG_RHI=vulkan
    KLANG_SCREEN=1440x900x24 KLANG_LINGER_S=30 timeout 120 tools/headless.sh "$0" inside "$@"
    exit
fi

name=$2 out=$3
start_s=10    # until the first page stands with its covers, drawn without a card
page_s=3
mini_s=3      # before its long line of artist and album begins to move

window() { xdotool search --sync --onlyvisible --name klang | tail -1; }
click() { xdotool mousemove "$1" "$2" sleep 0.2 click 1; }
# Held a moment: the settings' cards miss a click as short as `click`'s.
tap() { xdotool mousemove "$1" "$2" sleep 0.3 mousedown 1 sleep 0.3 mouseup 1; }

open() {
    "$KLANG_APP" --demo --width 1440 --height 900 "$@" &
    app=$!
    sleep $start_s
    xdotool windowfocus "$(window)"
}

# The service of this run: it would play on for its last seconds.
finish() {
    kill "$app" 2> /dev/null || true
    for pid in $(pgrep -x klangd); do
        if tr '\0' '\n' < "/proc/$pid/environ" 2> /dev/null | grep -qx "KLANG_SOCKET=$KLANG_SOCKET"; then
            kill "$pid"
        fi
    done
}
trap finish EXIT

# The album "Slow Light" among those heard last, then its button "Play".
play() {
    click 670 728
    sleep $page_s
    click 468 334
    sleep $page_s
    xdotool mousemove 900 800
    sleep $page_s
}

# The settings' card "Headphones", set up with a made-up profile, cut out.
headphones() {
    click 360 434    # the button in the player
    sleep $page_s
    click 506 510    # "Headphones"
    sleep $page_s
    tap 480 683      # "Set up headphones …"
    sleep $start_s
    tap 1293 188     # crossfeed "Medium"
    sleep $page_s
    tap 928 297      # "Find a profile …"
    sleep $page_s
    tap 760 400      # "I agree"; the demo asks nobody
    sleep $page_s
    xdotool windowfocus "$(window)"
    tap 900 339
    xdotool type --delay 150 Studio
    sleep $page_s
    tap 1353 413     # "Look" at the first profile
    sleep $page_s
    tap 784 731      # "Apply"
    sleep $page_s
    tap 932 297      # "Close the search"
    xdotool mousemove 1430 890
    sleep $page_s
}

case $name in
    start)
        open --mode jetzt
        # Away from the covers: the one under the pointer fades.
        xdotool mousemove 1430 890
        sleep $page_s
        import -window root "$out"
        ;;
    now)
        open --mode jetzt
        play
        import -window root "$out"
        ;;
    headphones)
        open --mode jetzt
        play
        headphones
        import -window root "$out"
        # The card alone; its last line ends a little higher in English.
        height=545
        [ "${DEMO_LANG:-}" = de ] || height=535
        magick "$out" -crop "687x$height+718+42" +repage "$out"
        ;;
    diary)
        open --mode jetzt
        play
        click 806 94     # the tab "Start"
        sleep $page_s
        xdotool mousemove 900 600
        for _ in $(seq 40); do xdotool click 5; done
        sleep $page_s
        click 900 846    # "Looking back"
        sleep $page_s
        click 1360 146   # "Listening history"
        xdotool mousemove 1430 890
        sleep $page_s
        import -window root "$out"
        ;;
    running)
        # The running waveform is the display the window remembers.
        mkdir -p "$XDG_CONFIG_HOME/klang"
        printf '[ui]\ndisplay=running\n' > "$XDG_CONFIG_HOME/klang/window-demo.conf"
        open --mode jetzt
        play
        sleep $start_s
        import -window root "$out"
        ;;
    mini)
        open --mode jetzt
        play
        kill "$app"
        "$KLANG_APP" --demo --mini &
        app=$!
        sleep $mini_s
        import -window "$(window)" "$out"
        # The cut corner has nothing behind it here.
        # Nor its edge; so the outermost pixels go.
        magick "$out" -shave 1x1 +repage "$out"
        width=$(identify -format '%w' "$out")
        magick "$out" -alpha set -fuzz 40% -fill none -draw "alpha $((width - 1)),0 floodfill" "$out"
        ;;
    globe)
        open --mode globus
        click 553 487     # "Agree"; the demo asks nobody
        sleep $start_s
        click 60 86       # "Search"
        sleep $page_s
        xdotool type --delay 40 Harbour
        sleep $page_s
        xdotool key Return
        sleep $start_s
        import -window root "$out"
        ;;
esac
