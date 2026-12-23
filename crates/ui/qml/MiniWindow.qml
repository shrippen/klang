import QtQuick
import QtQuick.Window
import QtQuick.Templates as T
import "commands.js" as Commands
import "mini.js" as Mini
import "volume.js" as Volume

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
    // What panels take of the screen. Qt does not say at which edge: at the one clicked.
    property int panelWidth: Math.max(0, Screen.width - Screen.desktopAvailableWidth)
    property int panelHeight: Math.max(0, Screen.height - Screen.desktopAvailableHeight)
    // Placed by itself where the compositor lets it; `MiniCorner.qml` anchors on Wayland.
    x: Screen.virtualX + (corner.left ? panelWidth + gap : Screen.width - panelWidth - width - gap)
    y: Screen.virtualY + (corner.top ? panelHeight + gap : Screen.height - panelHeight - height - gap)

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

    // The player's keys, as the buttons' tips name them.
    component Key: Shortcut { autoRepeat: false }
    Key {
        sequence: Commands.keys("toggle", "en")
        enabled: !(window.activeFocusItem instanceof T.AbstractButton)
        onActivated: Commands.playPause(window.klang, card.heard.running)
    }
    Key { sequence: Commands.keys("skip", "en"); onActivated: window.klang.skip() }
    Key { sequence: Commands.keys("back", "en"); onActivated: window.klang.back() }
    Key { sequence: Commands.keys("louder", "en"); autoRepeat: true; onActivated: Volume.nudge(window.klang, Volume.STEP) }
    Key { sequence: Commands.keys("quieter", "en"); autoRepeat: true; onActivated: Volume.nudge(window.klang, -Volume.STEP) }

    MiniPlayer {
        id: card
        objectName: "mini"
        anchors.fill: parent
        app: window.klang
        onOpenAsked: window.openAsked()
    }
}
