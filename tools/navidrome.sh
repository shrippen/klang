#!/usr/bin/env bash
# A Navidrome of our own in Docker with made-up music, for tests against a real server.
#
#   tools/navidrome.sh up      make the music if missing, start, wait for the scan
#   tools/navidrome.sh test    the live tests (crates/navidrome/tests/live.rs) and what a
#                               player does with it (crates/player/tests/server_{library,reports}.rs)
#   tools/navidrome.sh devices  the queue carried between two devices, each under a machine
#                               name of its own (crates/player/tests/server_queue.rs)
#   tools/navidrome.sh check   all of the above on fresh data, then down; for a summary
#   tools/navidrome.sh way      the way of a Navidrome plugin, from end to end (klangd against
#                               the plugin in KLANG_NAVIDROME_PLUGIN, a built musicgraph.ndp):
#                               a second server, without a road to the internet, its graph
#                               made up (tools/navidrome-graph.py). Needs Navidrome 0.66,
#                               its default here: before, the plugin does not load. `check`
#                               does it too where the variable is set; on an older server it
#                               only checks that klang offers no way, and says "skipped".
#   tools/navidrome.sh down    stop and remove the container; music and data stay
#   tools/navidrome.sh reset   down, and delete music and data
#
# KLANG_NAVIDROME_DIR moves music and data elsewhere, KLANG_NAVIDROME_VERSION picks the server,
# KLANG_NAVIDROME_NAME, KLANG_NAVIDROME_PORT and a folder of its own keep two checkouts apart.
# Containers and networks carry the script's label; it touches no others of these names.
set -euo pipefail
cd "$(dirname "$0")/.."

NAME="${KLANG_NAVIDROME_NAME:-klang-navidrome}"
# The first server that loads the way's plugin.
WAY_VERSION=0.66.0
VERSION="${KLANG_NAVIDROME_VERSION:-0.64.2}"
if [ "${1:-}" = way ]; then
    VERSION="${KLANG_NAVIDROME_VERSION:-$WAY_VERSION}"
fi
IMAGE="deluan/navidrome:$VERSION"
# On containers and networks this script made.
LABEL=klang.navidrome
# What `way_tests` returns where the server is too old for the plugin.
SKIPPED=77
# Not Navidrome's own 4533, which a real one may hold.
PORT="${KLANG_NAVIDROME_PORT:-4633}"
URL="http://127.0.0.1:$PORT"
USER_NAME=admin
# A throwaway: the server is reachable from this machine only and holds made-up tones.
PASSWORD=klang-local-test
DIR="${KLANG_NAVIDROME_DIR:-$HOME/.cache/claude/klang/navidrome}"
# Says a folder is this script's own, so `reset` deletes no other.
MARKER="$DIR/.klang-navidrome"
# One run at a time for a container, whatever its folder; the folder is locked too. `down`
# takes no lock on purpose: it also ends a running check.
LOCK="$HOME/.cache/claude/klang/${NAME#klang-}.lock"
# The way's server and its network: no road outwards, so the plugin cannot ask anybody.
WAY="$NAME-way"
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

# An album of its own for what Subsonic and Navidrome's own API must tell alike, and a
# song a test takes away. Made beside the rest, so music from before gets it too.
make_odd() {
    local dir="$DIR/music/Nils Ember/Odd Ends" part="$DIR/odd.part"
    # A run killed while a test had the second song aside: made anew.
    if [ -f "$DIR/gone.flac" ]; then
        rm -rf "${dir:?}" "${DIR:?}/gone.flac"
    fi
    [ -d "$dir" ] && return
    rm -rf "$part"
    mkdir -p "$part"
    ffmpeg -v error -nostdin -f lavfi -i "color=c=0x222222:s=300x300" -frames:v 1 "$part/cover.jpg"
    ffmpeg -v error -nostdin -f lavfi -i "color=c=0xdd2222:s=200x200" -frames:v 1 "$part/own.jpg"

    local of_album=(-metadata "album_artist=Nils Ember" -metadata "album=Odd Ends"
        -metadata "albumversion=Deluxe" -metadata date=2010 -metadata genre=Electronic)
    ffmpeg -v error -nostdin -f lavfi -i "sine=frequency=330:duration=21:sample_rate=96000" \
        -i "$part/own.jpg" -map 0:a -map 1:v -disposition:v attached_pic -c:v copy \
        -af volume=0.05 -ac 2 -c:a flac -sample_fmt s32 -bits_per_raw_sample 24 "${of_album[@]}" \
        -metadata "title=Many Tags" -metadata "subtitle=Live" -metadata track=1 -metadata disc=1 \
        -metadata "artist=Nils Ember; Juno Reed" -metadata "composer=Ada Quill" \
        -metadata "performer=Juno Reed (guitar)" -metadata bpm=96 \
        -metadata "work=Small Suite" -metadata "movementname=Andante" \
        -metadata movement=2 -metadata movementtotal=4 \
        -metadata "REPLAYGAIN_TRACK_GAIN=-4.50 dB" -metadata REPLAYGAIN_TRACK_PEAK=0.5 \
        -metadata "REPLAYGAIN_ALBUM_GAIN=-3.25 dB" -metadata REPLAYGAIN_ALBUM_PEAK=0.75 \
        "$part/1.flac"
    ffmpeg -v error -nostdin -f lavfi -i "sine=frequency=440:duration=20:sample_rate=44100" \
        -af volume=0.05 -ac 1 -c:a flac "${of_album[@]}" -metadata "artist=Nils Ember" \
        -metadata "title=Soon Gone" -metadata track=2 -metadata disc=1 "$part/2.flac"
    rm "$part/own.jpg"

    mkdir -p "${dir%/*}"
    mv "$part" "$dir"
}

claim_dir() {
    if [ -d "$DIR" ] && [ ! -f "$MARKER" ] && [ -n "$(ls -A "$DIR")" ]; then
        echo "$DIR is not empty and not made by this script" >&2
        exit 1
    fi
    mkdir -p "$DIR/data-$VERSION"
    touch "$MARKER"
}

# A call of the server's API with the test user; prints the answer.
api() {
    local call=$1
    shift
    curl -sf "$URL/rest/$call" -d "u=$USER_NAME" -d "p=$PASSWORD" -d v=1.16.1 -d c=script \
        -d f=json "$@"
}

# wait_for_scan [<music> <container>]
wait_for_scan() {
    local songs end=$((SECONDS + WAIT_S)) status
    songs=$(find "${1:-$DIR/music}" -name '*.flac' | wc -l)
    while ((SECONDS < end)); do
        status=$(api getScanStatus 2>/dev/null || true)
        if curl -sf "$URL/ping" >/dev/null 2>&1 &&
            [[ $status == *'"scanning":false'* && $status == *"\"count\":$songs,"* ]]; then
            echo "$URL  user $USER_NAME  password $PASSWORD  ($songs songs)"
            return
        fi
        sleep 0.5
    done
    echo "no finished scan after ${WAIT_S}s; see: docker logs ${2:-$NAME} (check keeps them in its log)" >&2
    exit 1
}

# require_ours <container|network> <name>: says no where one of that name is there without the
# script's label: somebody else's, or one from before the label.
require_ours() {
    local kind=$1 name=$2 labels=.Config.Labels remove="docker rm -f" label
    if [ "$kind" = network ]; then
        labels=.Labels
        remove="docker network rm"
    fi
    # Not there: free to use.
    label=$(docker "$kind" inspect -f "{{index $labels \"$LABEL\"}}" "$name" 2>/dev/null) || return 0
    [ -n "$label" ] && return
    echo "the $kind $name was not made by this script: nothing done. Left over from an" >&2
    echo "older one? Then: $remove $name" >&2
    return 1
}

remove_container() {
    local name=${1:-$NAME}
    require_ours container "$name"
    if [ -n "$(docker ps -aq --filter "name=^/$name\$")" ]; then
        docker rm -f "$name" >/dev/null
    fi
}

# start_server <name> <data> <music> <docker args>...
start_server() {
    local name=$1 data=$2 music=$3
    shift 3
    remove_container "$name"
    docker run -d --name "$name" --label "$LABEL=1" --restart no --user "$(id -u):$(id -g)" "$@" \
        -v "$data:/data" -v "$music:/music:ro" \
        -e "ND_DEVAUTOCREATEADMINPASSWORD=$PASSWORD" \
        -e ND_AUTHREQUESTLIMIT=0 \
        -e ND_ENABLEINSIGHTSCOLLECTOR=false \
        -e ND_ENABLEEXTERNALSERVICES=false \
        -e ND_LASTFM_ENABLED=false \
        -e ND_SPOTIFY_ID= -e ND_SPOTIFY_SECRET= \
        -e ND_DEEZER_ENABLED=false \
        -e ND_LISTENBRAINZ_ENABLED=false \
        "$IMAGE" >/dev/null
}

# The way's server and network, left behind where a run was killed.
remove_way() {
    remove_container "$WAY"
    require_ours network "$WAY"
    docker network rm "$WAY" >/dev/null 2>&1 || true
}

up() {
    require_ours container "$NAME"
    claim_dir
    make_music
    make_odd
    start_server "$NAME" "$DIR/data-$VERSION" "$DIR/music" -p "127.0.0.1:$PORT:4533"
    wait_for_scan
}

reset() {
    remove_container
    remove_way
    [ -e "$DIR" ] || return 0
    if [ ! -f "$MARKER" ]; then
        echo "$DIR was not made by this script: nothing deleted" >&2
        exit 1
    fi
    rm -rf "${DIR:?}"/data* "${DIR:?}"/check-*.log "${DIR:?}/gone.flac" "${DIR:?}/way-music" \
        "${DIR:?}/way-music.part" "${DIR:?}/music" "${DIR:?}/music.part" "${DIR:?}/odd.part" "${DIR:?}/tmp" "$MARKER"
    rmdir "$DIR"
}

# An internet radio for the server to keep; nothing plays it.
make_radio() {
    [[ $(api getInternetRadioStations) == *'"Local Test"'* ]] && return
    api createInternetRadioStation -d "name=Local Test" \
        -d "streamUrl=http://127.0.0.1:9/none" >/dev/null
}

# The tests of one crate against the server: silent, off the session bus, temp files in the
# script's folder.
live_tests() {
    local crate=$1
    shift
    mkdir -p "$DIR/tmp"
    KLANG_DEVICE=alsa:null DBUS_SESSION_BUS_ADDRESS=disabled: TMPDIR="$DIR/tmp" \
        KLANG_TEST_NAVIDROME_URL="$URL" \
        KLANG_TEST_NAVIDROME_USER="$USER_NAME" \
        KLANG_TEST_NAVIDROME_PASSWORD="$PASSWORD" \
        KLANG_TEST_NAVIDROME_MUSIC="$DIR/music" \
        cargo test -p "$crate" "$@"
}

client_tests() {
    live_tests klang-navidrome --test live -- --ignored "$@"
}

player_tests() {
    make_radio
    live_tests klang-player --no-fail-fast --test server_library --test server_reports \
        -- --ignored "$@"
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
        device_part a desk-a "${run[@]}"
        device_part b desk-b "${run[@]}"
        device_part back desk-a "${run[@]}"
    )
    rm -rf "${dir:?}"
}

# The songs of the made-up graph, silent: "Step 01 Again" shares its artist's album.
make_way_music() {
    local dir="$DIR/way-music" part="$DIR/way-music.part" artist title
    [ -d "$dir" ] && return
    rm -rf "$part"
    mkdir -p "$part"
    while IFS=$'\t' read -r artist title; do
        spawn ffmpeg -v error -nostdin -f lavfi -i anullsrc=r=8000:cl=mono -t 20 -c:a flac \
            -metadata "artist=$artist" -metadata "album_artist=$artist" -metadata "album=$artist" \
            -metadata "title=$title" "$part/$title.flac"
    done < <(python3 tools/navidrome-graph.py --songs)
    wait

    # As in `make_music`.
    local made wanted
    made=$(find "$part" -name '*.flac' -size +0 | wc -l)
    wanted=$(python3 tools/navidrome-graph.py --songs | wc -l)
    if ((made != wanted)); then
        echo "only $made songs of $wanted were made" >&2
        exit 1
    fi
    mv "$part" "$dir"
}

# Turns the plugin on; says what the server said where it refuses.
enable_plugin() {
    local token answer code
    token=$(curl -sf "$URL/auth/login" -H 'Content-Type: application/json' \
        -d "{\"username\":\"$USER_NAME\",\"password\":\"$PASSWORD\"}" |
        sed 's/.*"token":"\([^"]*\)".*/\1/')
    answer=$(curl -s -w '\n%{http_code}' -X PUT "$URL/api/plugin/musicgraph" \
        -H "X-ND-Authorization: Bearer $token" -H 'Content-Type: application/json' \
        -d '{"enabled":true,"allUsers":true,"allLibraries":true}')
    code=${answer##*$'\n'}
    [ "$code" = 200 ] && return
    echo "$answer" | head -c 200
    return 1
}

# The way's tests of klangd against the way's server.
way_test() {
    KLANG_TEST_WAY_GRAPH="$1" live_tests klang-daemon -- --ignored --test-threads=1 "${@:2}"
}

# Whether the server is too old to load the plugin.
before_way() {
    [ "$(printf '%s\n' "$VERSION" "$WAY_VERSION" | sort -V | head -n 1)" != "$WAY_VERSION" ]
}

# A server of its own with the plugin: first off, then on over the made-up graph. In a
# subshell, so that server and network go however it ends.
way_tests() (
    local plugin=${KLANG_NAVIDROME_PLUGIN:?set it to a built musicgraph.ndp}
    local data="$DIR/data-way-$VERSION" refused
    local storage="$data/plugins/musicgraph/storage"

    require_ours container "$WAY"
    require_ours network "$WAY"
    claim_dir
    make_way_music
    rm -rf "${data:?}"
    mkdir -p "$storage"
    cp "$plugin" "$data/plugins/musicgraph.ndp"
    # There from the start: the plugin then downloads none.
    python3 tools/navidrome-graph.py "$storage/graph.octograph"

    # What the server said is shown where a part failed. No log: no container was started.
    trap 'code=$?
          if ((code != 0 && code != SKIPPED)); then
              docker logs "$WAY" 2>&1 | sed "s/$PASSWORD/***/g" | tail -50 || true
          fi
          remove_container "$WAY"
          docker network rm "$WAY" >/dev/null 2>&1 || true' EXIT
    remove_container "$WAY"
    docker network inspect "$WAY" >/dev/null 2>&1 ||
        docker network create --internal --label "$LABEL=1" "$WAY" >/dev/null
    start_server "$WAY" "$data" "$DIR/way-music" --network "$WAY" -e ND_PLUGINS_ENABLED=true
    URL="http://$(docker inspect -f '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' "$WAY"):4533"
    wait_for_scan "$DIR/way-music" "$WAY" | sed "s/$PASSWORD/***/g"

    way_test "$storage/graph.octograph" live_way::a_server_without
    if before_way; then
        echo "Navidrome $VERSION does not load the plugin: only checked that no way is offered"
        return "$SKIPPED"
    fi
    if ! refused=$(enable_plugin); then
        echo "the plugin was not turned on: $refused" >&2
        return 1
    fi
    way_test "$storage/graph.octograph" live_way::a_way_of live_way::a_plugin
)

# One run at a time for the container and for the folder: runs delete data in it.
take_locks() {
    local name_lock dir_lock
    mkdir -p "${LOCK%/*}" "$DIR"
    exec {name_lock}>"$LOCK"
    exec {dir_lock}<"$DIR"
    # Marked while still empty: a run refused later must not leave a folder `reset` refuses.
    [ -n "$(ls -A "$DIR")" ] || touch "$MARKER"
    if ! flock -n "$name_lock" || ! flock -n "$dir_lock"; then
        echo "another run uses $NAME or $DIR" >&2
        exit 1
    fi
}

# What the server said goes into the log before its container is gone, the password it
# names at its first start blotted out.
end_check() {
    docker logs "$NAME" 2>&1 | sed "s/$PASSWORD/***/g" >>"$CHECK_LOG" || true
    remove_container
}

# Everything against a server with fresh data, the container gone afterwards however it ends.
check() {
    local part code failed=0 summary="" parts=(client_tests player_tests device_tests)
    if [ -n "${KLANG_NAVIDROME_PLUGIN:-}" ]; then
        parts+=(way_tests)
        require_ours container "$WAY"
        require_ours network "$WAY"
    fi
    require_ours container "$NAME"
    claim_dir
    rm -rf "${DIR:?}/data-$VERSION"
    CHECK_LOG="$DIR/check-$VERSION.log"
    : >"$CHECK_LOG"

    trap end_check EXIT
    set +e
    (set -e && up)
    code=$?
    set -e
    if ((code != 0)); then
        summary="  up: FAILED ($code)"$'\n'
        failed=1
        parts=()
    fi

    for part in "${parts[@]}"; do
        set +e
        (set -e && "$part") >>"$CHECK_LOG" 2>&1
        code=$?
        set -e
        if ((code == 0)); then
            summary+="  $part: ok"$'\n'
        elif ((code == SKIPPED)); then
            summary+="  $part: skipped (the plugin needs Navidrome $WAY_VERSION)"$'\n'
        else
            summary+="  $part: FAILED ($code)"$'\n'
            failed=1
        fi
    done

    echo "Navidrome $VERSION at $(git rev-parse --short HEAD): $( ((failed)) && echo FAILED || echo ok)"
    printf '%s' "$summary"
    grep -E '^test result|^test .*FAILED$' "$CHECK_LOG" || true
    echo "log: $CHECK_LOG"
    return "$failed"
}

command=${1:-}
shift || true
case "$command" in
    up | test | check | devices | way) take_locks ;;
    reset) [ ! -d "$DIR" ] || take_locks ;;
esac
case "$command" in
    up) up ;;
    down)
        remove_container
        remove_way
        ;;
    reset) reset ;;
    test)
        require_ours container "$NAME"
        client_tests "$@" && player_tests "$@"
        ;;
    check) check ;;
    devices)
        require_ours container "$NAME"
        device_tests
        ;;
    way)
        if before_way; then
            echo "way needs Navidrome $WAY_VERSION or later, not $VERSION" >&2
            exit 2
        fi
        way_tests
        ;;
    *)
        echo "usage: tools/navidrome.sh up|down|reset|test|devices|way|check" >&2
        exit 2
        ;;
esac
