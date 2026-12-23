import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "displays.js" as Maths
import "lang.js" as Lang

// The display over the seek slider and its name; the name opens all of them, running, to choose
// from.
//
//   ▁▂▄▆█▇▅▃▂▁      the chosen one
//        Wellenform ▾
ColumnLayout {
    id: displays

    /** The KlangApp object. */
    property var app
    /** The chosen one, of displays.js NAMES. */
    property string chosen: "wave"
    /** A song is running: the moving displays move. */
    property bool live: false
    // What the waveform shows (see Waveform.qml).
    property string songId: ""
    property real position: 0
    property real length: 0
    property bool playable: false

    /** The person chose another one. */
    signal picked(string name)

    readonly property string shown: Maths.known(chosen)

    spacing: 0

    DisplayNames { id: names }

    QtObject {
        id: sizes
        readonly property real cellWidth: KanteStyle.unit(172)
        readonly property real previewHeight: KanteStyle.unit(76)
        readonly property int columns: 2
    }

    DisplayView {
        Layout.fillWidth: true
        app: displays.app
        name: displays.shown
        live: displays.live
        songId: displays.songId
        position: displays.position
        length: displays.length
        playable: displays.playable
    }

    QQC2.AbstractButton {
        id: label
        objectName: "displayName"
        Layout.alignment: Qt.AlignRight
        padding: KanteStyle.unit(3)
        text: names[displays.shown]
        activeFocusOnTab: true
        Accessible.name: Lang.t("Anzeige: %1. Andere wählen", "Display: %1. Choose another").arg(text)
        onClicked: choice.openAt(label)
        Keys.onReturnPressed: function (event) { KanteStyle.pressByKey(label, event) }
        Keys.onEnterPressed: function (event) { KanteStyle.pressByKey(label, event) }

        contentItem: DisplayMark {
            text: label.text + " ▾"
            color: label.hovered ? KanteStyle.textColor : KanteStyle.mutedTextColor
        }
        background: Rectangle {
            color: "transparent"
            border.width: label.visualFocus ? KanteStyle.lineWidth : 0
            border.color: KanteStyle.focusColor
        }
    }

    KantePopover {
        id: choice
        objectName: "displayChoice"
        title: Lang.t("Anzeige", "Display")
        onOpened: cells.itemAt(Maths.NAMES.indexOf(displays.shown)).forceActiveFocus(Qt.TabFocusReason)

        Grid {
            columns: sizes.columns
            spacing: KanteStyle.unit(8)

            Repeater {
                id: cells
                model: Maths.NAMES

                QQC2.AbstractButton {
                    id: cell
                    required property string modelData
                    required property int index
                    readonly property bool chosen: modelData === displays.shown

                    objectName: "choose_" + modelData
                    width: sizes.cellWidth
                    padding: KanteStyle.unit(6)
                    text: names[modelData]
                    activeFocusOnTab: true
                    Accessible.name: chosen ? Lang.t("%1, gewählt", "%1, chosen").arg(text) : text

                    // The person's choice closes the popup.
                    onClicked: {
                        choice.close()
                        displays.picked(modelData)
                    }
                    Keys.onReturnPressed: function (event) { KanteStyle.pressByKey(cell, event) }
                    Keys.onEnterPressed: function (event) { KanteStyle.pressByKey(cell, event) }

                    // Arrows walk the grid.
                    function go(by) {
                        var next = cells.itemAt(index + by)
                        if (next) {
                            next.forceActiveFocus(Qt.TabFocusReason)
                        }
                    }
                    Keys.onLeftPressed: go(-1)
                    Keys.onRightPressed: go(1)
                    Keys.onUpPressed: go(-sizes.columns)
                    Keys.onDownPressed: go(sizes.columns)

                    background: Rectangle {
                        color: cell.chosen ? KanteStyle.selectionColor : "transparent"
                        border.width: cell.visualFocus || cell.chosen ? KanteStyle.lineWidth : KanteStyle.borderWidth
                        border.color: cell.visualFocus ? KanteStyle.focusColor
                            : cell.chosen ? KanteStyle.accentColor : KanteStyle.frameColor
                    }
                    contentItem: Column {
                        spacing: KanteStyle.unit(4)
                        Item {
                            width: parent.width
                            height: sizes.previewHeight
                            // Built only while the popup shows: only then do all of them run.
                            // Disabled: a tap on it is the cell's.
                            Loader {
                                objectName: "preview_" + cell.modelData
                                active: choice.visible
                                enabled: false
                                width: parent.width
                                anchors.verticalCenter: parent.verticalCenter
                                sourceComponent: DisplayView {
                                    app: displays.app
                                    name: cell.modelData
                                    live: displays.live
                                    songId: displays.songId
                                    position: displays.position
                                    length: displays.length
                                    // The card's own waveform loads it.
                                    asks: displays.shown !== "wave"
                                }
                            }
                        }
                        DisplayMark {
                            text: (cell.chosen ? "✓ " : "") + cell.text
                            color: KanteStyle.textColor
                        }
                    }
                }
            }
        }
    }
}
