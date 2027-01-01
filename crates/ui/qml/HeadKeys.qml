import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import Kante
import "lang.js" as Lang
import "tempo.js" as Tempo

// The buttons beside the song's name in "Jetzt", what is used most first. More than three
// stand in two rows, the shorter one centred under the other, so none stands alone.
//
//   three (a station)     five                       seven
//   [▤][✦][⏱]            [♥][▤][✦]                 [♥][▤][ⓘ][✦]
//                           [⏱][🎧]                   [⏱][🎧][110 %]
GridLayout {
    id: keys

    /** The KlangApp object. */
    property var app
    property bool wide: false
    property bool on: false
    property var song: null
    /** The internet radio on, or null. */
    property var air: null
    /** The player's parsed status. */
    property var status: ({})
    property var sleep: ({ kind: "off", left: null })
    /** What the square turns to: cover, lyrics, visualizer. */
    property int nextFace: 0
    /** The sleep timer in words, "" when off. */
    readonly property string sleepWaits: sleeper.waitsFor
    signal turn()
    signal bookletWanted()
    signal magicWanted()
    signal setUpWanted()
    /** Klangzauber's variant while one is heard, else "". */
    property string magic: ""

    // As the buttons below say when each is shown.
    readonly property bool hearted: !air || !!air.song
    readonly property bool booked: wide && on
    readonly property bool added: !!air && !!air.song
    readonly property bool timed: on && Tempo.of(status) !== null
    // A song's badge stands beside its stars; a station has only this place for it.
    readonly property bool pathed: !!air && !!status.path
    // Which of the buttons below are there, in their order.
    readonly property var there: [hearted, true, booked, added, on, on, true, pathed, timed]
    readonly property int shown: there.filter(Boolean).length
    readonly property int inOneRow: 3
    readonly property int perRow: shown > inOneRow ? Math.ceil(shown / 2) : shown

    // A button takes two columns, so the shorter row can start half a button in.
    function place() {
        var at = 0
        for (var i = 0; i < there.length; i++) {
            if (!there[i]) {
                continue
            }
            var low = at >= perRow
            var button = children[i]
            button.Layout.row = low ? 1 : 0
            button.Layout.column = low ? 2 * (at - perRow) + 2 * perRow - shown : 2 * at
            button.Layout.columnSpan = 2
            at += 1
        }
    }
    onThereChanged: place()
    Component.onCompleted: place()

    columns: 2 * perRow
    rowSpacing: KanteStyle.unit(4)
    columnSpacing: KanteStyle.unit(4)

    HeartButton {
        visible: keys.hearted
        Layout.alignment: Qt.AlignCenter
        app: keys.app
        item: keys.air ? keys.air.song : keys.song
    }
    KanteToolButton {
        objectName: "read"
        Layout.alignment: Qt.AlignCenter
        display: QQC2.AbstractButton.IconOnly
        // What comes next: the cover, the words or the display.
        icon.name: ["view-media-album-cover", "view-media-lyrics", "view-media-visualization"][keys.nextFace]
        text: [Lang.t("Cover zeigen", "Show the cover"), Lang.t("Songtext zeigen", "Show the lyrics"),
               Lang.t("Visualizer zeigen", "Show the visualizer")][keys.nextFace]
        QQC2.ToolTip.text: text
        QQC2.ToolTip.visible: hovered
        onClicked: keys.turn()
    }
    KanteToolButton {
        objectName: "booklet"
        visible: keys.booked
        Layout.alignment: Qt.AlignCenter
        enabled: !keys.air
        display: QQC2.AbstractButton.IconOnly
        icon.name: "documentinfo"
        text: Lang.t("Beiheft", "Booklet")
        QQC2.ToolTip.text: text
        QQC2.ToolTip.visible: hovered
        onClicked: keys.bookletWanted()
    }
    // The station's song, once the library has it.
    AddButton {
        visible: keys.added
        Layout.alignment: Qt.AlignCenter
        app: keys.app
        songs: keys.added ? [keys.air.song] : []
    }
    KanteToolButton {
        objectName: "magic"
        visible: keys.on
        Layout.alignment: Qt.AlignCenter
        display: QQC2.AbstractButton.IconOnly
        icon.name: "tools-wizard"
        text: keys.magic !== "" ? keys.magic : Lang.t("Klangzauber", "Sound magic")
        checked: keys.magic !== ""
        // `checked` only shows the mark: a tap does not toggle it.
        checkable: false
        // Plasma's style marks no button that cannot be toggled: the symbol takes the accent.
        // In Kante the button itself does, and the symbol keeps its ink.
        icon.color: checked && !KanteStyle.themed ? KanteStyle.accentColor : "transparent"
        QQC2.ToolTip.text: text
        QQC2.ToolTip.visible: hovered
        onClicked: keys.magicWanted()
    }
    SleepButton {
        id: sleeper
        visible: keys.on
        Layout.alignment: Qt.AlignCenter
        app: keys.app
        sleep: keys.sleep
        live: keys.air !== null
    }
    HeadphoneButton {
        Layout.alignment: Qt.AlignCenter
        app: keys.app
        status: keys.status
        onSetUp: keys.setUpWanted()
    }
    PathBadge {
        Layout.alignment: Qt.AlignCenter
        display: QQC2.AbstractButton.IconOnly
        app: keys.app
        status: keys.air ? keys.status : ({})
    }
    // As wide as its widest mark: nothing moves when the tempo changes.
    TempoButton {
        visible: keys.on && tempo !== null
        Layout.alignment: Qt.AlignCenter
        Layout.preferredWidth: widest.implicitWidth
        Layout.preferredHeight: widest.implicitHeight
        app: keys.app
        tempo: Tempo.of(keys.status)

        KanteToolButton {
            id: widest
            visible: false
            display: QQC2.AbstractButton.TextOnly
            text: Tempo.label(Tempo.MAX)
        }
    }
}
