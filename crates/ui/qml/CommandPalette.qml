import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import Kante
import "lang.js" as Lang
import "commands.js" as Commands

// The command palette: a field over the commands that fit what is typed. Enter runs the chosen
// one through the same calls as the buttons and keys, Escape closes.
//
//   ┌────────────────────────────┐
//   │ [ Befehl suchen …        ] │
//   │ ▌Lauter              Ctrl+↑ │
//   │  Leiser              Ctrl+↓ │
//   └────────────────────────────┘
QQC2.Popup {
    id: palette

    /** The KlangApp object. */
    property var app
    /** The PlayerPage: tabs, volume, search and the window. */
    property var page
    /** The modes it can open: [{id, de, en}]. */
    property var modes: []

    readonly property string lang: Lang.t("de", "en")
    readonly property var all: Commands.commands({ modes: modes })
    readonly property var shown: Commands.matches(all, field.text, lang)
    property int current: 0

    // Runs one command. Opening a mode or the settings removes the page: later, as the page's
    // own `leaveFor` does.
    function run(id) {
        var words = Commands.searchText(id)
        if (words !== null) {
            page.searchFor(words)
            return
        }
        var parts = id.split(":")
        switch (parts[0]) {
        case "toggle": page.playPause(); break
        case "skip": app.skip(); break
        case "back": app.back(); break
        case "louder": page.louder(page.volumeStep); break
        case "quieter": page.louder(-page.volumeStep); break
        case "shuffle": app.shuffle(); break
        case "repeat": app.repeat(parts[1]); break
        case "sleep": app.sleep(parts[1], parseInt(parts[2])); break
        case "tab": page.goTo(parseInt(parts[1])); break
        case "settings": Qt.callLater(page.window.openSettings); break
        case "mode": page.leaveFor(parts[1]); break
        }
    }

    function fire() {
        if (current < 0 || current >= shown.length) {
            return
        }
        var id = shown[current].id
        close()
        run(id)
    }

    function move(step) {
        if (shown.length > 0) {
            current = (current + step + shown.length) % shown.length
        }
    }

    onShownChanged: current = 0
    onAboutToShow: {
        field.text = ""
        current = 0
    }
    onOpened: field.forceActiveFocus()

    parent: QQC2.Overlay.overlay
    x: parent ? Math.round((parent.width - width) / 2) : 0
    y: KanteStyle.unit(72)
    width: parent ? Math.min(KanteStyle.unit(560), parent.width - 2 * KanteStyle.unit(16)) : KanteStyle.unit(560)
    padding: KanteStyle.unit(14)
    topPadding: KanteStyle.unit(14) + (KanteStyle.themed ? KanteStyle.unit(3) : 0)
    modal: true
    focus: true
    closePolicy: QQC2.Popup.CloseOnEscape | QQC2.Popup.CloseOnPressOutside

    // A property, not a child: children go into the content.
    readonly property Item skin: KantePopupSkin { popup: palette }

    contentItem: ColumnLayout {
        spacing: KanteStyle.unit(10)

        KanteTextField {
            id: field
            objectName: "paletteField"
            Layout.fillWidth: true
            placeholderText: Lang.t("Befehl suchen …", "Search commands …")
            Accessible.name: Lang.t("Befehle", "Commands")
            inputMethodHints: Qt.ImhNoPredictiveText
            Keys.onPressed: function (event) {
                switch (event.key) {
                case Qt.Key_Down: palette.move(1); break
                case Qt.Key_Up: palette.move(-1); break
                case Qt.Key_Return:
                case Qt.Key_Enter: palette.fire(); break
                default: return
                }
                event.accepted = true
            }
        }

        ListView {
            id: list
            objectName: "paletteList"
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(contentHeight, KanteStyle.unit(360))
            clip: true
            interactive: contentHeight > height
            model: palette.shown
            currentIndex: palette.current
            onCurrentIndexChanged: positionViewAtIndex(currentIndex, ListView.Contain)

            delegate: Item {
                id: row
                required property var modelData
                required property int index
                readonly property bool selected: index === palette.current

                width: ListView.view.width
                height: KanteStyle.heightMedium
                Accessible.role: Accessible.ListItem
                Accessible.name: Commands.nameOf(modelData, palette.lang)
                Accessible.selected: selected

                Rectangle {
                    visible: row.selected
                    anchors.fill: parent
                    color: KanteStyle.selectionColor
                    Rectangle {
                        width: KanteStyle.unit(3)
                        height: parent.height
                        color: KanteStyle.focusColor
                    }
                }
                RowLayout {
                    anchors { fill: parent; leftMargin: KanteStyle.unit(12); rightMargin: KanteStyle.unit(8) }
                    spacing: KanteStyle.unit(8)

                    KanteIcon {
                        Layout.preferredWidth: KanteStyle.unit(16)
                        Layout.preferredHeight: KanteStyle.unit(16)
                        iconSource: row.modelData.icon
                        color: KanteStyle.mutedTextColor
                    }
                    Text {
                        Layout.fillWidth: true
                        text: Commands.nameOf(row.modelData, palette.lang)
                        color: KanteStyle.textColor
                        font: KanteStyle.defaultFont
                        elide: Text.ElideRight
                        Accessible.ignored: true
                    }
                    KanteKeycap {
                        visible: row.modelData.keys !== ""
                        text: row.modelData.keys
                    }
                }
                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    onPositionChanged: palette.current = row.index
                    onClicked: {
                        palette.current = row.index
                        palette.fire()
                    }
                }
            }
        }
    }
}
