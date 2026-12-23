import QtQuick
import QtQuick.Controls as QQC2
import Kante
import "displays.js" as Maths
import "lang.js" as Lang

// The display or visualizer in the cover's square, and its name in the corner, which opens all
// of them, running, to choose from. A click beside what takes it (the waveform seeks) turns the
// cover on.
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
    property real position: 0
    property real length: 0
    property bool playable: false
    /** False where the waveform under the cover loads the song's wave. */
    property bool asks: true
    /** The song's waveform could not be loaded, and why ("" if nobody knows). */
    property bool waveFailed: false
    property string waveReason: ""
    /** The square is on the screen; scrolled away the picture rests. */
    property bool inSight: true

    /** The person chose another one. */
    signal picked(string name)
    /** The person clicked the picture. */
    signal turned()

    readonly property string shown: Maths.knownCover(chosen)
    /** A visualizer fills the square; a display with axes stands on a card, under the name. */
    readonly property bool picture: Maths.VISUALS.indexOf(shown) >= 0

    DisplayNames { id: names }

    QtObject {
        id: sizes
        readonly property real inset: KanteStyle.unit(8)
        readonly property real margin: KanteStyle.unit(14)
        readonly property int columns: 3
        readonly property real cellMost: KanteStyle.unit(136)
        // Window left for the popover around its cells, and under each cell for the name.
        readonly property real around: KanteStyle.unit(70)
        readonly property real word: KanteStyle.unit(30)
        readonly property real cell: Math.min(cellMost, (square.Window.width - around) / columns,
            (square.Window.height - around - columns * word) / columns)
    }

    KantePolygon {
        anchors.fill: parent
        visible: !square.picture
        fillColor: KanteStyle.sunkenColor
        cutTopRight: KanteStyle.chamfer * 2
        cutBottomLeft: KanteStyle.chamfer * 2
    }
    MouseArea {
        anchors.fill: parent
        onClicked: square.turned()
    }
    Item {
        id: room
        anchors.fill: parent
        anchors.margins: square.picture ? 0 : sizes.margin
        anchors.topMargin: square.picture ? 0 : label.height + 2 * sizes.inset

        // The waveform shows nothing without its data: here nothing else would say so.
        QQC2.Label {
            objectName: "waveNote"
            visible: square.shown === "wave" && !(view.item && view.item.ready)
            anchors.centerIn: parent
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap
            textFormat: Text.PlainText
            color: KanteStyle.mutedTextColor
            text: square.songId === "" ? Lang.t("Gerade läuft kein Song.", "No song is playing.")
                : !square.waveFailed ? Lang.t("Wellenform lädt …", "Loading the waveform …")
                : [Lang.t("Keine Wellenform", "No waveform"), square.waveReason].filter(Boolean).join(": ")
        }
        DisplayView {
            id: view
            visible: square.inSight
            width: parent.width
            height: Maths.heightIn(square.shown, width, parent.height)
            anchors.verticalCenter: parent.verticalCenter
            app: square.app
            name: square.shown
            live: square.live
            songId: square.songId
            position: square.position
            length: square.length
            playable: square.playable
            tint: square.tint
            asks: square.asks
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
        Accessible.name: Lang.t("Anzeige: %1. Andere wählen", "Display: %1. Choose another").arg(text)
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
        offered: Maths.COVER
        chosen: square.shown
        columns: sizes.columns
        cellWidth: sizes.cell
        previewHeight: sizes.cell - KanteStyle.unit(12)
        live: square.live
        songId: square.songId
        position: square.position
        length: square.length
        tint: square.tint
        asks: square.asks && square.shown !== "wave"
        onPicked: function (name) { square.picked(name) }
    }
}
