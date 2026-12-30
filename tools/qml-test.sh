#!/usr/bin/env bash
# Runs the QML unit tests in crates/ui/qml/tests offscreen (no window): in Qt's plain style
# and in Plasma's, which the real window has and which takes wheel and keys differently.
# Each file is a process of its own, a few at a time. Needs Qt 6's qmltestrunner;
# /usr/bin/qmltestrunner may be Qt 5's, which cannot read these files.
#
#   tools/qml-test.sh [tst_file.qml ...]      QML_JOBS=4: how many at a time
set -euo pipefail
cd "$(dirname "$0")/.."

export RUNNER="${QMLTESTRUNNER:-/usr/lib/qt6/bin/qmltestrunner}"
export QT_QPA_PLATFORM=offscreen
# As under Plasma, where its platform theme is there: without one Qt finds no symbols and a
# button shows its words. Set QT_QPA_PLATFORMTHEME to test another.
PLUGINS="${RUNNER%/bin/*}/plugins"
if [ -z "${QT_QPA_PLATFORMTHEME:-}" ] && [ -e "$PLUGINS/platformthemes/KDEPlasmaPlatformTheme6.so" ]; then
    export QT_QPA_PLATFORMTHEME=kde
fi
# ShellCase reads modes/modes.yaml.
export QML_XHR_ALLOW_FILE_READ=1
# tst_memory_kept copies the example window.conf.
export QML_XHR_ALLOW_FILE_WRITE=1
# Its folder; Qt does not make it before writing there.
mkdir -p "${XDG_CACHE_HOME:-$HOME/.cache}/qmltestrunner"
# On a busy disk, writing the compiled files takes longer than the tests.
export QML_DISABLE_DISK_CACHE=1
TESTS=crates/ui/qml/tests
STYLES=(Fusion org.kde.desktop)
JOBS="${QML_JOBS:-4}"

files=("$@")
if [ ${#files[@]} -eq 0 ]; then
    mapfile -t files < <(cd "$TESTS" && ls tst_*.qml)
fi

# One file in one style; its output in one piece, so that two files never mix.
one() {
    local out code=0
    out=$(QT_QUICK_CONTROLS_STYLE="$1" "$RUNNER" -import crates/ui/qml -input "$TESTS/$2" 2>&1) || code=$?
    printf '== %s %s\n%s\n' "$1" "$2" "$out"
    # A runner that died says no totals.
    grep -q '^Totals:' <<<"$out" || { echo "FAIL!  : $2 ended without a result ($1, exit $code)"; return 1; }
    return "$code"
}
export -f one
export TESTS

log=$(mktemp)
trap 'rm -f "$log"' EXIT
code=0
for style in "${STYLES[@]}"; do
    for file in "${files[@]}"; do
        printf '%s\0%s\0' "$style" "$file"
    done
done | xargs -0 -n 2 -P "$JOBS" bash -c 'one "$@"' _ | tee "$log" || code=1

awk '/^Totals:/ { passed += $2; failed += $4 } END { printf "All: %d passed, %d failed\n", passed, failed }' "$log"
exit "$code"
