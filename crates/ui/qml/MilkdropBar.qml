import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang

// Milkdrop's buttons over the picture: seen under the pointer or with the focus, always
// there for keys and screen readers.
FocusScope {
    id: bar

    property var milk
    property string name: ""
    /** What the screen button does: from a window's picture to full screen, or back. */
    enum Screen { Enter, Leave }
    property int offers: MilkdropBar.Screen.Enter
    /** The pointer is over the picture. */
    property bool pointed: false
    /** Little room: only "next" and "hold", no name. */
    property bool compact: false

    readonly property bool shown: pointed || activeFocus

    implicitWidth: row.implicitWidth + 2 * ground.border.width
    implicitHeight: row.implicitHeight + 2 * ground.border.width
    opacity: shown ? 1 : 0

    // Readable on any picture.
    Rectangle {
        id: ground
        anchors.fill: parent
        color: KanteStyle.dialogColor
        opacity: 0.85
        border.width: KanteStyle.borderWidth
        border.color: KanteStyle.frameColor
    }

    component Key: KanteToolButton {
        display: QQC2.AbstractButton.IconOnly
        activeFocusOnTab: true
        Accessible.name: text
        QQC2.ToolTip.text: text
        QQC2.ToolTip.visible: hovered || visualFocus
    }

    RowLayout {
        id: row
        anchors.fill: parent
        anchors.margins: ground.border.width
        spacing: 0

        Key {
            objectName: "milkPrevious"
            visible: !bar.compact
            icon.name: "media-skip-backward"
            text: Lang.t("Voriges Preset", "Previous preset")
            onClicked: bar.milk.ask("previous")
        }
        Key {
            objectName: "milkNext"
            icon.name: "media-skip-forward"
            text: Lang.t("Nächstes Preset", "Next preset")
            onClicked: bar.milk.ask("next")
        }
        Key {
            objectName: "milkHold"
            icon.name: "window-pin"
            checkable: true
            checked: !!bar.milk && bar.milk.held
            text: checked ? Lang.t("Preset wieder wechseln lassen", "Let the preset change again")
                          : Lang.t("Preset festhalten", "Hold the preset")
            onClicked: bar.milk.held = !bar.milk.held
        }
        Key {
            objectName: "milkFavorite"
            readonly property bool unreadable: !!bar.milk && bar.milk.readable === null
            enabled: !!bar.milk && bar.milk.fingerprint !== ""
            visible: !bar.compact
            checkable: true
            checked: !!bar.milk && bar.milk.favorite
            icon.name: checked ? "starred-symbolic" : "non-starred-symbolic"
            text: unreadable ? Lang.t("klang kann die Favoritenliste nicht lesen; sie bleibt in window.conf unverändert.",
                                      "klang cannot read the list of favourites; it stays in window.conf as it is.")
                : checked ? Lang.t("Preset aus den Favoriten nehmen", "Take the preset out of the favourites")
                          : Lang.t("Preset zu den Favoriten", "Add the preset to the favourites")
            onClicked: {
                bar.milk.toggleFavorite()
                // the click has turned the button by itself, kept or not
                checked = Qt.binding(function () { return !!bar.milk && bar.milk.favorite })
            }
        }
        Key {
            objectName: "milkFull"
            readonly property bool leaves: bar.offers === MilkdropBar.Screen.Leave
            visible: !bar.compact
            icon.name: leaves ? "view-restore" : "view-fullscreen"
            text: leaves ? Lang.t("Vollbild beenden", "Leave full screen") : Lang.t("Vollbild", "Full screen")
            onClicked: bar.milk.askFull()
        }
        QQC2.Label {
            objectName: "milkName"
            visible: !bar.compact
            Layout.fillWidth: true
            Layout.leftMargin: KanteStyle.unit(6)
            Layout.rightMargin: KanteStyle.unit(6)
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: bar.name
            Accessible.name: Lang.t("Preset: %1", "Preset: %1").arg(bar.name)
            HoverHandler { id: over }
            QQC2.ToolTip.text: KanteStyle.tipText(bar.name)
            QQC2.ToolTip.visible: over.hovered && truncated
        }
    }
}
