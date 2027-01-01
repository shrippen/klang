import QtQuick
import QtQuick.Templates as T
import "commands.js" as Commands

// Space, the window's key for play and pause. A control that the keys reached takes it instead:
//
//   focus on a chip, a tab bar, a row …  ── by Tab, arrows ──▶ Space works the control
//                                        ── by a click ──────▶ Space plays and pauses
//
// A button takes it however it got the focus. Fill the window with it: it watches the presses.
Item {
    id: key

    /** Off while the window has no player's keys. */
    property bool armed: true
    signal activated()

    // Over everything, to see every press; it takes none.
    z: 1000

    readonly property Item focused: Window.activeFocusItem
    // Whether the focus got where it is without the pointer. QML does not tell an Item why.
    property bool byKeys: false
    onFocusedChanged: byKeys = !press.down

    PointHandler {
        id: press
        acceptedButtons: Qt.AllButtons
        // Held a moment past the release: a row takes the focus by its tap.
        property bool down: false
        onActiveChanged: {
            if (!active) {
                Qt.callLater(lift)
                return
            }
            down = true
            key.byKeys = false
        }
        function lift() { down = active }
    }

    // What Space works, by what the control says it is. A slider or a list of lines has
    // nothing to press.
    function pressable(item) {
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
