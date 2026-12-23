import QtQuick
import ".."

// `ShellWindow` as `Main.qml` sizes it, for `ShellCase`.
ShellWindow {
    width: 900
    height: 700
    visible: true
    property int uiStyle: 1
    function arg(name, fallback) { return fallback }
}
