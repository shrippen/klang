import QtQuick
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang

// Moves a row of a list the person sorts: dragged by this, or over its menu, as a playlist's
// songs are (keys, screen reader).
KanteToolButton {
    id: grip

    property int index: 0
    property int count: 0
    /** The row's name, for who cannot see which row this is. */
    property string name: ""
    /** A row with its gap: a drag that far passes one row. */
    property real step: 1
    /** How far the row is dragged, for it to follow. */
    readonly property real offset: drag.active ? drag.activeTranslation.y : 0
    /** The row is wanted at `to`. */
    signal moved(int to)

    function go(to) {
        var at = Math.max(0, Math.min(count - 1, to))
        if (at !== index) {
            moved(at)
        }
    }

    objectName: "grip"
    display: QQC2.AbstractButton.IconOnly
    icon.name: "handle-sort"
    // A fixed word for the tool tip; the row's name is the server's and only said.
    text: Lang.t("Verschieben", "Move")
    Accessible.name: Lang.t("%1 verschieben", "Move %1").arg(name)
    QQC2.ToolTip.text: text
    QQC2.ToolTip.visible: hovered && !menu.visible
    onClicked: menu.open()
    Keys.onReturnPressed: menu.open()
    Keys.onEnterPressed: menu.open()

    DragHandler {
        id: drag
        // The row follows `offset`, not this button alone.
        target: null
        xAxis.enabled: false
        property real far: 0
        onActiveTranslationChanged: {
            if (active) {
                far = activeTranslation.y
            }
        }
        onActiveChanged: {
            if (!active) {
                grip.go(grip.index + Math.round(far / grip.step))
                far = 0
            }
        }
    }
    QQC2.Menu {
        id: menu
        objectName: "gripMenu"
        y: grip.height
        KantePopupSkin { popup: menu }
        KanteMenuItem {
            objectName: "moveUp"
            icon.name: "go-up"
            enabled: grip.index > 0
            text: Lang.t("Nach oben", "Move up")
            onTriggered: grip.go(grip.index - 1)
        }
        KanteMenuItem {
            objectName: "moveDown"
            icon.name: "go-down"
            enabled: grip.index < grip.count - 1
            text: Lang.t("Nach unten", "Move down")
            onTriggered: grip.go(grip.index + 1)
        }
    }
}
