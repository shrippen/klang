import QtQuick
import QtQuick.Controls as QQC2
import Kante
import "displays.js" as Maths
import "lang.js" as Lang

// Displays to choose from, in a popover: each a still picture, the one pointed at or with the
// focus running.
KantePopover {
    id: choice

    /** The KlangApp object. */
    property var app
    /** The names offered (displays.js), and the chosen one. */
    property var offered: []
    property string chosen: ""
    property int columns: 2
    property real cellWidth: KanteStyle.unit(172)
    property real previewHeight: KanteStyle.unit(76)
    // What the previews show (see DisplayView.qml).
    property bool live: false
    property string songId: ""
    property real position: 0
    property real length: 0
    property color tint: "transparent"
    property bool asks: true
    /** MilkdropState. */
    property var milk: null

    /** The person chose this one; the popover is closed. */
    signal picked(string name)

    title: Lang.t("Visualizer", "Visualizer")
    onOpened: cells.itemAt(Math.max(0, offered.indexOf(chosen))).forceActiveFocus(Qt.TabFocusReason)

    DisplayNames { id: names }

    /** The cell under the pointer, -1 if none. */
    property int pointed: -1
    onClosed: pointed = -1

    // A display with axes needs this width for its marks: a narrower preview is it, scaled down.
    readonly property real drawnWidth: KanteStyle.unit(160)

    Grid {
        columns: choice.columns
        spacing: KanteStyle.unit(8)

        Repeater {
            id: cells
            model: choice.offered

            QQC2.AbstractButton {
                id: cell
                required property string modelData
                required property int index
                readonly property bool chosen: modelData === choice.chosen

                objectName: "choose_" + modelData
                width: choice.cellWidth
                padding: KanteStyle.unit(6)
                text: names[modelData]
                activeFocusOnTab: true
                Accessible.name: chosen ? Lang.t("%1, gewählt", "%1, chosen").arg(text) : text

                // The person's choice closes the popup.
                onClicked: {
                    choice.close()
                    choice.picked(modelData)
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
                Keys.onUpPressed: go(-choice.columns)
                Keys.onDownPressed: go(choice.columns)

                HoverHandler {
                    onHoveredChanged: {
                        if (hovered) {
                            choice.pointed = cell.index
                        } else if (choice.pointed === cell.index) {
                            choice.pointed = -1
                        }
                    }
                }
                // The pointer goes before the focus.
                readonly property bool runs: choice.pointed >= 0 ? choice.pointed === index : activeFocus

                background: Rectangle {
                    color: cell.chosen ? KanteStyle.selectionColor : "transparent"
                    border.width: cell.visualFocus || cell.chosen ? KanteStyle.lineWidth : KanteStyle.borderWidth
                    border.color: cell.visualFocus ? KanteStyle.focusColor
                        : cell.chosen ? KanteStyle.accentColor : KanteStyle.frameColor
                }
                contentItem: Column {
                    spacing: KanteStyle.unit(4)
                    Item {
                        id: room
                        width: parent.width
                        height: choice.previewHeight
                        readonly property real shrink: Maths.VISUALS.indexOf(cell.modelData) >= 0
                            ? 1 : Math.min(1, width / choice.drawnWidth)
                        // Built as the popup opens, complete at once.
                        // Disabled: a tap on it is the cell's.
                        Loader {
                            objectName: "preview_" + cell.modelData
                            active: choice.visible
                            enabled: false
                            anchors.centerIn: parent
                            width: room.width / room.shrink
                            height: Maths.heightIn(cell.modelData, width, room.height / room.shrink)
                            scale: room.shrink
                            sourceComponent: DisplayView {
                                app: choice.app
                                name: cell.modelData
                                live: choice.live && cell.runs
                                songId: choice.songId
                                position: choice.position
                                length: choice.length
                                tint: choice.tint
                                asks: choice.asks
                                milk: choice.milk
                                preview: true
                            }
                        }
                    }
                    DisplayMark {
                        width: parent.width
                        elide: Text.ElideRight
                        text: (cell.chosen ? "✓ " : "") + cell.text
                        color: KanteStyle.textColor
                    }
                }
            }
        }
    }
}
