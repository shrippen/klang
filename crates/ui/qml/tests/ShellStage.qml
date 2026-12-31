import QtQuick
import ".."

// `ShellWindow` as `Main.qml` sizes it, for `ShellCase`.
ShellWindow {
    width: 900
    height: 700
    visible: true
    function arg(name, fallback) { return fallback }
}
