import QtQuick
import QtQuick.Templates as T
import "commands.js" as Commands

// Space, the window's key for play and pause. A control that the keys reached takes it instead.
// The last input decides, not how the focus moved: Qt and the pages hand it back on their own.
//
//   Tab, arrows, Home, End ──▶ Space works the focused chip, tab bar, row …
//   a press, mouse or touch ─▶ Space plays and pauses
//
// A button takes it however it got the focus.
Item {
    id: key

    /** Off while the window has no player's keys. */
    property bool armed: true
    signal activated()

    readonly property Item focused: Window.activeFocusItem
    // Over Qt's overlay (1000001): the press watcher sees what lands in a popup, too.
    readonly property real overPopups: 2000000
    property bool byKeys: false
    readonly property var movers: [Qt.Key_Tab, Qt.Key_Backtab, Qt.Key_Up, Qt.Key_Down,
                                   Qt.Key_Left, Qt.Key_Right, Qt.Key_Home, Qt.Key_End]

    // Every key asks the focused item first whether a shortcut may have it: heard there, and
    // left as it is. With Ctrl, Alt or Meta it is a command, not a move.
    Connections {
        target: key.focused ? key.focused.Keys : null
        function onShortcutOverride(event) {
            var command = event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)
            if (!command && key.movers.indexOf(event.key) >= 0) {
                key.byKeys = true
            }
        }
    }

    // Sees every press and takes none: over the whole window, also while this page is covered.
    // Not a child of the overlay: popups there would no longer close by a press beside them.
    Item {
        parent: key.Window.contentItem
        anchors.fill: parent
        z: key.overPopups
        PointHandler {
            acceptedButtons: Qt.AllButtons
            onActiveChanged: {
                if (active) {
                    key.byKeys = false
                }
            }
        }
    }
    // What Space works, by what the control says it is. A slider or a list of lines has
    // nothing to press.
    function pressable(item) {
        // A row that only tells says so: Kante's rows are all list items.
        if (item.actionless === true) {
            return false
        }
        switch (item.Accessible.role) {
        case Accessible.Button:
        case Accessible.CheckBox:
        case Accessible.RadioButton:
        case Accessible.Link:
        case Accessible.ListItem:
        case Accessible.PageTabList:
        case Accessible.Dial:
            return true
        }
        return false
    }
    function taken() {
        if (!focused) {
            return false
        }
        return focused instanceof T.AbstractButton || byKeys && pressable(focused)
    }

    Shortcut {
        objectName: "key " + sequence
        sequence: Commands.keys("toggle", "en")
        enabled: key.armed && !key.taken()
        // Held down, it acts once: Space would pause and play on and on.
        autoRepeat: false
        onActivated: key.activated()
    }
}
