#!/bin/bash
# Has the picture grown slower? Builds `examples/cost.rs` at a commit (A) and as the files
# stand now (B), runs the two in turn (A B A B …) for about a minute and prints the medians.
#
#   crates/buehne/tools/compare.sh <commit|folder> [width height]     default 3840 2160
#
# A folder is taken as a checkout to build as A. Each side measures with its own cost.rs, so
# A needs one.
set -euo pipefail

FRAMES=30          # timed per look and run
SECONDS_WANTED=60  # of measuring
ROUNDS_LEAST=3
TIER=high

[ $# -ge 1 ] || { echo "usage: $0 <commit|folder> [width height]" >&2; exit 2; }
width=${2:-3840}
height=${3:-2160}
repo=$(cd "$(dirname "$0")/../../.." && pwd)
cache=${KLANG_CACHE:-$HOME/.cache/claude/klang}/compare
mkdir -p "$cache"

if [ -d "$1" ]; then
    before=$(cd "$1" && pwd)
else
    hash=$(git -C "$repo" rev-parse --verify "$1^{tree}")
    before=$cache/tree-$hash
    rm -rf "$before"
    mkdir "$before"
    # -m: new times, so that cargo sees files of another commit as changed.
    git -C "$repo" archive "$hash" | tar -x -m -C "$before"
fi
[ -f "$before/crates/buehne/examples/cost.rs" ] || {
    echo "$1 has no crates/buehne/examples/cost.rs: nothing to measure with" >&2
    exit 1
}

# build <checkout> <target folder> <name>: the measuring program as $cache/<name>
build() {
    echo "building $3 from $1" >&2
    (cd "$1" && CARGO_TARGET_DIR=$2 cargo build --release --quiet -p klang-buehne --example cost)
    cp "$2/release/examples/cost" "$cache/$3"
}
build "$before" "$cache/target-a" a
build "$repo" "${CARGO_TARGET_DIR:-$repo/target}" b

runs=$(mktemp "$cache/runs.XXXXXX")
trap 'rm -f "$runs"' EXIT
start=$SECONDS
round=0
while [ "$round" -lt "$ROUNDS_LEAST" ] || [ $((SECONDS - start)) -lt "$SECONDS_WANTED" ]; do
    round=$((round + 1))
    for side in a b; do
        echo "round $round, $side" >&2
        "$cache/$side" "$width" "$height" --tier "$TIER" --frames "$FRAMES" --brief |
            sed "s/^/$side $round /" >>"$runs"
    done
done

echo "${width}x$height, tier $TIER, $round rounds; A = $1, B = $repo as it is"
# Lines: side round look tier card step draw p95 (the card's 95 %). A checkout from before
# prints no p95 and no `wechsel`: they read 0, and `wechsel` stays out of `all`.
awk '
function median(list,    n, v, i, j, t) {
    n = split(list, v, " ")
    for (i = 2; i <= n; i++) {
        for (j = i; j > 1 && v[j - 1] + 0 > v[j] + 0; j--) { t = v[j]; v[j] = v[j - 1]; v[j - 1] = t }
    }
    return n % 2 ? v[(n + 1) / 2] : (v[n / 2] + v[n / 2 + 1]) / 2
}
function line(name, a, b) {
    printf "%-10s %-5s %10.3f %10.3f %10s\n", name, kind, a, b, (a > 0 ? sprintf("%+.1f %%", (b / a - 1) * 100) : "-")
}
{
    if (!($3 in seen)) { seen[$3] = 1; looks[++count] = $3 }
    for (k = 1; k <= 4; k++) {
        of[$1, $3, k] = of[$1, $3, k] " " ($(4 + k) + 0)
        if ($3 != "wechsel") { sum[$1, $2, k] += $(4 + k) }
    }
    rounds[$2] = 1
}
END {
    split("card step draw p95", kinds, " ")
    printf "%-10s %-5s %10s %10s %10s\n", "look", "ms", "A", "B", "B to A"
    for (k = 1; k <= 4; k++) {
        kind = kinds[k]
        for (i = 1; i <= count; i++) { line(looks[i], median(of["a", looks[i], k]), median(of["b", looks[i], k])) }
        a = ""; b = ""
        for (r in rounds) { a = a " " sum["a", r, k]; b = b " " sum["b", r, k] }
        line("all", median(a), median(b))
    }
}' "$runs"
