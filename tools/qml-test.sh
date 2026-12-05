#!/usr/bin/env bash
# Runs the QML unit tests in crates/ui/qml/tests offscreen (no window). Needs Qt 6's
# qmltestrunner; /usr/bin/qmltestrunner may be Qt 5's, which cannot read these files.
#
#   tools/qml-test.sh
set -euo pipefail
cd "$(dirname "$0")/.."

RUNNER="${QMLTESTRUNNER:-/usr/lib/qt6/bin/qmltestrunner}"

QT_QPA_PLATFORM=offscreen "$RUNNER" -import crates/ui/qml -input crates/ui/qml/tests
