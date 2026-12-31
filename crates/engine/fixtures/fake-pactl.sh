#!/bin/sh
# Stands in for pactl in the tests: a link to it in a folder of its own, which holds what it
# says (`default`, `sinks`). `event` there makes `subscribe` tell of a change, `end` end.
here=$(dirname "$0")
case "$*" in
get-default-sink)
    if [ -e "$here/hang" ]; then exec sleep 60; fi
    cat "$here/default"
    ;;
'--format=json list sinks') cat "$here/sinks" ;;
subscribe)
    echo >>"$here/subscribed"
    while [ -d "$here" ]; do
        if [ -e "$here/event" ]; then
            rm "$here/event"
            echo "Event 'change' on server"
        fi
        if [ -e "$here/end" ]; then
            rm "$here/end"
            exit 0
        fi
        sleep 0.02
    done
    ;;
*) exit 1 ;;
esac
