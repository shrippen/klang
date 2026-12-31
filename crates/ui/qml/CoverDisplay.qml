import QtQuick
import QtQuick.Controls as QQC2
import Kante
import "displays.js" as Maths
import "lang.js" as Lang

// The display or visualizer in the cover's square, and its name in the corner, which opens all
// of them to choose from.
//
//   ┌Night city ▾─┐
//   │             ╲
//   │   picture   │
//   ╲_____________┘
Item {
    id: square

    /** The KlangApp object. */
    property var app
    /** The chosen one, of displays.js COVER. */
    property string chosen: "night"
    property color tint: "transparent"
    // What DisplayView shows.
    property bool live: false
    property string songId: ""
    property var art: null
    /** `status.onAir`; on a station only what needs no song is offered. */
    property var air: null
    property real position: 0
    property real length: 0
    property bool playable: false
    /** The Waveform under the cover, if it loads the song's wave; null: the one here does. */
    property Item loader: null
    /** MilkdropState. */
    property var milk: null
    /** The square is on the screen; scrolled away the picture rests. */
    property bool inSight: true
    /** The list it stands in and that list's `Wheel` (see DisplayView). */
    property Flickable within: null
    property var pager: null

    /** The person chose another one. */
    signal picked(string name)

    readonly property string shown: Maths.shownCover(chosen, air !== null)
    /** A visualizer fills the square; a display with axes stands on a card, under the name. */
    readonly property bool picture: Maths.VISUALS.indexOf(shown) >= 0

    DisplayNames { id: names }

    QtObject {
        id: sizes
        readonly property real inset: KanteStyle.unit(8)
        readonly property real margin: KanteStyle.unit(14)
        readonly property int columns: 3
        readonly property int rows: Math.ceil(Maths.COVER.length / columns)
        readonly property real cellMost: KanteStyle.unit(136)
        // Window left for the popover around its cells, and under each cell for the name.
        readonly property real around: KanteStyle.unit(70)
        readonly property real word: KanteStyle.unit(30)
        readonly property real cell: Math.min(cellMost, (square.Window.width - around) / columns,
            (square.Window.height - around - rows * word) / rows)
    }

    KantePolygon {
        anchors.fill: parent
        visible: !square.picture
        fillColor: KanteStyle.sunkenColor
        cutTopRight: KanteStyle.chamfer * 2
        cutBottomLeft: KanteStyle.chamfer * 2
    }
    Item {
        id: room
        anchors.fill: parent
        anchors.margins: square.picture ? 0 : sizes.margin
        anchors.topMargin: square.picture ? 0 : label.height + 2 * sizes.inset

        // Without its data the waveform is a flat line: the words over it say why.
        QQC2.Label {
            readonly property var by: square.loader || view.item
            objectName: "waveNote"
            visible: square.shown === "wave" && !(view.item && view.item.ready)
            anchors.bottom: parent.verticalCenter
            anchors.bottomMargin: sizes.inset
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap
            textFormat: Text.PlainText
            color: KanteStyle.mutedTextColor
            text: square.songId === "" ? Lang.t("Gerade läuft kein Song.", "No song is playing.")
                : !by || !by.failed ? Lang.t("Wellenform lädt …", "Loading the waveform …")
                : [Lang.t("Keine Wellenform", "No waveform"), by.reason].filter(Boolean).join(": ")
        }
        DisplayView {
            within: square.within
            pager: square.pager
            id: view
            visible: square.inSight
            width: parent.width
            height: Maths.heightIn(square.shown, width, parent.height)
            anchors.verticalCenter: parent.verticalCenter
            app: square.app
            name: square.shown
            live: square.live
            songId: square.songId
            art: square.art
            air: square.air
            position: square.position
            length: square.length
            playable: square.playable
            tint: square.tint
            asks: square.loader === null
            milk: square.milk
            inSight: square.inSight
        }
    }

    QQC2.AbstractButton {
        id: label
        objectName: "visualName"
        x: sizes.inset
        y: sizes.inset
        padding: KanteStyle.unit(5)
        text: names[square.shown]
        activeFocusOnTab: true
        Accessible.name: Lang.t("Visualizer: %1. Anderen wählen", "Visualizer: %1. Choose another").arg(text)
        onClicked: choice.openAt(label)
        Keys.onReturnPressed: function (event) { KanteStyle.pressByKey(label, event) }
        Keys.onEnterPressed: function (event) { KanteStyle.pressByKey(label, event) }

        contentItem: DisplayMark {
            text: label.text + " ▾"
            color: KanteStyle.textColor
        }
        // Readable on any picture.
        background: Rectangle {
            color: KanteStyle.dialogColor
            opacity: label.hovered || label.visualFocus ? 1 : 0.85
            border.width: label.visualFocus ? KanteStyle.lineWidth : KanteStyle.borderWidth
            border.color: label.visualFocus ? KanteStyle.focusColor : KanteStyle.frameColor
        }
    }

    DisplayChoice {
        id: choice
        objectName: "visualChoice"
        app: square.app
        offered: Maths.offered(square.air !== null)
        chosen: square.shown
        columns: sizes.columns
        cellWidth: sizes.cell
        previewHeight: sizes.cell - KanteStyle.unit(12)
        live: square.live
        songId: square.songId
        position: square.position
        length: square.length
        tint: square.tint
        asks: square.loader === null && square.shown !== "wave"
        milk: square.milk
        onPicked: function (name) { square.picked(name) }
    }
}
