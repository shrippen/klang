import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "displays.js" as Maths
import "lang.js" as Lang

// The display over the seek slider and its name; the name opens all of them to choose from.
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
    /** False where another waveform on the page loads the song's wave. */
    property bool asks: true
    /** False where it is scrolled out of its list. */
    property bool inSight: true
    /** The list it stands in and that list's `Wheel` (see DisplayView). */
    property Flickable within: null
    property var pager: null

    /** The person chose another one. */
    signal picked(string name)

    readonly property string shown: Maths.known(chosen)
    /** What is shown, e.g. the Waveform. */
    readonly property Item shownItem: view.item

    spacing: 0

    DisplayNames { id: names }

    DisplayView {
        within: displays.within
        pager: displays.pager
        id: view
        Layout.fillWidth: true
        app: displays.app
        name: displays.shown
        live: displays.live
        songId: displays.songId
        position: displays.position
        length: displays.length
        playable: displays.playable
        inSight: displays.inSight
    }

    QQC2.AbstractButton {
        id: label
        objectName: "displayName"
        Layout.alignment: Qt.AlignRight
        padding: KanteStyle.unit(3)
        text: names[displays.shown]
        activeFocusOnTab: true
        Accessible.name: Lang.t("Visualizer: %1. Anderen wählen", "Visualizer: %1. Choose another").arg(text)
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

    DisplayChoice {
        id: choice
        objectName: "displayChoice"
        app: displays.app
        offered: Maths.NAMES
        chosen: displays.shown
        live: displays.live
        songId: displays.songId
        position: displays.position
        length: displays.length
        // The card's own waveform loads it.
        asks: displays.asks && displays.shown !== "wave"
        onPicked: function (name) { displays.picked(name) }
    }
}
