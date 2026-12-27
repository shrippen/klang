#!/usr/bin/env bash
# A Navidrome of our own in Docker with made-up music, for tests against a real server.
#
#   tools/navidrome.sh up      make the music if missing, start, wait for the scan
#   tools/navidrome.sh test    the live tests (crates/navidrome/tests/live.rs) against it
#   tools/navidrome.sh devices  the queue carried between two devices, each under a machine
#                               name of its own (crates/player/tests/server_queue.rs)
#   tools/navidrome.sh down    stop and remove the container; music and data stay
#   tools/navidrome.sh reset   down, and delete music and data
#
# KLANG_NAVIDROME_DIR moves music and data elsewhere.
set -euo pipefail
cd "$(dirname "$0")/.."

NAME=klang-navidrome
IMAGE=deluan/navidrome:0.64.2
# Not Navidrome's own 4533, which a real one may hold.
PORT=4633
URL="http://127.0.0.1:$PORT"
USER_NAME=admin
# A throwaway: the server is reachable from this machine only and holds made-up tones.
PASSWORD=klang-local-test
DIR="${KLANG_NAVIDROME_DIR:-$HOME/.cache/claude/klang/navidrome}"
# Says a folder is this script's own, so `reset` deletes no other.
MARKER="$DIR/.klang-navidrome"
# Songs of the album for the long-playlist case.
LONG_SONGS=400
JOBS=8
WAIT_S=60

# tone <file> <seconds> <hz> <rate> <artist> <album> <year> <genre> <track> <title>
tone() {
    ffmpeg -v error -nostdin -f lavfi -i "sine=frequency=$3:duration=$2:sample_rate=$4" \
        -af volume=0.05 -ac 1 -c:a flac \
        -metadata "artist=$5" -metadata "album_artist=$5" -metadata "album=$6" \
        -metadata "date=$7" -metadata "genre=$8" -metadata "track=$9" \
        -metadata "title=${10}" "$1"
}

# Runs a command in the background, at most JOBS at once.
spawn() {
    while (($(jobs -rp | wc -l) >= JOBS)); do
        wait -n
    done
    "$@" &
}

# album <folder> <colour> <artist> <album> <year> <genre> <seconds:title>...
album() {
    local dir="$1/$3/$4" colour=$2 artist=$3 name=$4 year=$5 genre=$6 track=0 song
    shift 6
    mkdir -p "$dir"
    ffmpeg -v error -nostdin -f lavfi -i "color=c=$colour:s=300x300" -frames:v 1 "$dir/cover.jpg"
    for song; do
        track=$((track + 1))
        spawn tone "$dir/$track.flac" "${song%%:*}" $((220 + track * 55)) 44100 \
            "$artist" "$name" "$year" "$genre" "$track" "${song#*:}"
    done
}

# The music is built beside its place and renamed, so a broken run leaves none.
make_music() {
    [ -d "$DIR/music" ] && return
    local part="$DIR/music.part" i long
    rm -rf "$part"

    album "$part" 0x336699 "Ada Quill" "Neon Harbour" 2001 Electronic \
        "22:Night Drive" "20:Quay Lights" "25:Salt Static" "21:Last Ferry"
    album "$part" 0x993355 "Ada Quill" "Paper Moons" 2004 Electronic \
        "24:Fold" "20:Crease" "30:Kite Weather"
    album "$part" 0x338855 "The Lanterns" "Slow Orchard" 1998 Folk \
        "23:Windfall" "26:Ladder" "20:Cider" "22:Bare Branch" "21:Frost"
    album "$part" 0xaa7722 "Mira Voss" "Glass Rooms" 2015 Ambient \
        "28:Atrium" "20:Stairwell" "27:Skylight"

    long="$part/Mira Voss/Many Small Things"
    mkdir -p "$long"
    for i in $(seq 1 "$LONG_SONGS"); do
        spawn tone "$long/$i.flac" 1 $((200 + i)) 8000 \
            "Mira Voss" "Many Small Things" 2020 Ambient "$i" "$(printf 'Short %03d' "$i")"
    done
    wait

    # `wait` alone hides a failed job: count what came out.
    local made
    made=$(find "$part" -name '*.flac' -size +0 | wc -l)
    if ((made != LONG_SONGS + 15)); then
        echo "only $made songs were made" >&2
        exit 1
    fi
    mv "$part" "$DIR/music"
}

claim_dir() {
    if [ -d "$DIR" ] && [ ! -f "$MARKER" ] && [ -n "$(ls -A "$DIR")" ]; then
        echo "$DIR is not empty and not made by this script" >&2
        exit 1
    fi
    mkdir -p "$DIR/data"
    touch "$MARKER"
}

# A call of the server's API with the test user; prints the answer.
api() {
    curl -sf "$URL/rest/$1" -d "u=$USER_NAME" -d "p=$PASSWORD" -d v=1.16.1 -d c=script -d f=json
}

wait_for_scan() {
    local songs end=$((SECONDS + WAIT_S)) status
    songs=$(find "$DIR/music" -name '*.flac' | wc -l)
    while ((SECONDS < end)); do
        status=$(api getScanStatus 2>/dev/null || true)
        if curl -sf "$URL/ping" >/dev/null 2>&1 &&
            [[ $status == *'"scanning":false'* && $status == *"\"count\":$songs,"* ]]; then
            echo "$URL  user $USER_NAME  password $PASSWORD  ($songs songs)"
            return
        fi
        sleep 0.5
    done
    echo "no finished scan after ${WAIT_S}s; see: docker logs $NAME" >&2
    exit 1
}

remove_container() {
    if [ -n "$(docker ps -aq --filter "name=^/$NAME\$")" ]; then
        docker rm -f "$NAME" >/dev/null
    fi
}

up() {
    claim_dir
    make_music
    remove_container
    docker run -d --name "$NAME" --restart no --user "$(id -u):$(id -g)" \
        -p "127.0.0.1:$PORT:4533" \
        -v "$DIR/data:/data" -v "$DIR/music:/music:ro" \
        -e "ND_DEVAUTOCREATEADMINPASSWORD=$PASSWORD" \
        -e ND_ENABLEINSIGHTSCOLLECTOR=false \
        -e ND_ENABLEEXTERNALSERVICES=false \
        -e ND_LASTFM_ENABLED=false \
        -e ND_SPOTIFY_ID= -e ND_SPOTIFY_SECRET= \
        -e ND_DEEZER_ENABLED=false \
        -e ND_LISTENBRAINZ_ENABLED=false \
        "$IMAGE" >/dev/null
    wait_for_scan
}

reset() {
    remove_container
    [ -e "$DIR" ] || return 0
    if [ ! -f "$MARKER" ]; then
        echo "$DIR was not made by this script: nothing deleted" >&2
        exit 1
    fi
    rm -rf "${DIR:?}/data" "${DIR:?}/music" "${DIR:?}/music.part" "${DIR:?}/tmp" "$MARKER"
    rmdir "$DIR"
}

live_tests() {
    mkdir -p "$DIR/tmp"
    # Silent and off the session bus, temp files in the script's folder.
    KLANG_DEVICE=alsa:null DBUS_SESSION_BUS_ADDRESS='' TMPDIR="$DIR/tmp" \
        KLANG_TEST_NAVIDROME_URL="$URL" \
        KLANG_TEST_NAVIDROME_USER="$USER_NAME" \
        KLANG_TEST_NAVIDROME_PASSWORD="$PASSWORD" \
        cargo test -p klang-navidrome --test live -- --ignored "$@"
}

# One part of the two-device test, on a machine named `name` (needs user namespaces).
device_part() {
    local part=$1 name=$2
    shift 2
    KLANG_TEST_PART="$part" unshare --user --map-root-user --uts \
        sh -c 'hostname "$1" && shift && exec "$@"' sh "$name" "$@"
}

device_tests() {
    local dir="$DIR/tmp/devices"
    rm -rf "${dir:?}"
    mkdir -p "$dir"
    local run=(cargo test -p klang-player --test server_queue -- --ignored)
    # Built before the names change.
    cargo test -p klang-player --test server_queue --no-run
    (
        export DBUS_SESSION_BUS_ADDRESS='' TMPDIR="$DIR/tmp" KLANG_TEST_DIR="$dir" \
            KLANG_TEST_NAVIDROME_URL="$URL" \
            KLANG_TEST_NAVIDROME_USER="$USER_NAME" \
            KLANG_TEST_NAVIDROME_PASSWORD="$PASSWORD"
        device_part a geralt-a "${run[@]}"
        device_part b geralt-b "${run[@]}"
        device_part back geralt-a "${run[@]}"
    )
    rm -rf "${dir:?}"
}

command=${1:-}
shift || true
case "$command" in
    up) up ;;
    down) remove_container ;;
    reset) reset ;;
    test) live_tests "$@" ;;
    devices) device_tests ;;
    *)
        echo "usage: tools/navidrome.sh up|down|reset|test|devices" >&2
        exit 2
        ;;
esac
