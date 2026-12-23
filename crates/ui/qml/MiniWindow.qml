import QtQuick
import QtQuick.Window
import "mini.js" as Mini

// The miniplayer's window: no frame, as large as its card, in a corner of the screen. Esc or a
// close asks to end; a click elsewhere hides it and leaves the end to whoever opened it.
Window {
    id: window

    /** The KlangApp object. */
    property var klang
    /** As `Mini.corner` says. */
    property var corner: Mini.corner(null, [])
    signal openAsked()
    signal closeAsked()
    signal abandoned()

    /** From the screen's edges. */
    readonly property int gap: 8

    title: "klang mini"
    flags: Qt.Window | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
    color: "transparent"
    width: card.implicitWidth
    height: card.implicitHeight
    // Placed by itself where the compositor lets it; `MiniCorner.qml` anchors on Wayland.
    x: Screen.virtualX + (corner.left ? gap : Screen.width - width - gap)
    y: Screen.virtualY + (corner.top ? gap : Math.min(Screen.height, Screen.desktopAvailableHeight) - height - gap)

    // Shown only once built: a layer surface must be set up before it is visible.
    visible: false
    Component.onCompleted: {
        visible = true
        requestActivate()
    }

    // Only a window that was in front can lose it.
    property bool wasActive: false
    onActiveChanged: {
        if (active) {
            wasActive = true
            return
        }
        if (wasActive && visible) {
            visible = false
            abandoned()
        }
    }
    onClosing: closeAsked()

    Shortcut {
        sequence: "Escape"
        onActivated: window.closeAsked()
    }

    MiniPlayer {
        id: card
        objectName: "mini"
        anchors.fill: parent
        app: window.klang
        onOpenAsked: window.openAsked()
    }
}
