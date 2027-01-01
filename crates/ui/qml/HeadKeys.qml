import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import Kante
import "lang.js" as Lang
import "tempo.js" as Tempo

// The buttons beside the song's name in "Jetzt", what is used most first. More than three
// stand in two rows, the shorter one centred under the other, so none stands alone.
// Their places follow from what each wants shown (`there`), in one binding. Not from
// `visible`: that is false on a covered page too, and the page's head would shrink.
//
//   three (no song)      four (a station)     seven
//   [♥][▤][🎧]           [▤][✦]               [♥][▤][ⓘ][✦]
//                          [⏱][🎧]                [⏱][🎧][110 %]
Item {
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
    signal magicWanted(Item anchor)
    /** Klangzauber's popup is open: it says more than the tooltip. */
    property bool magicOpen: false
    /** The booklet is in sight. */
    property bool bookletOpen: false
    readonly property alias magicButton: magicKey
    signal setUpWanted()
    /** Klangzauber's variant while one is heard, else "". */
    property string magic: ""

    // As the buttons below say when each is shown.
    readonly property bool hearted: !air || !!air.song
    readonly property bool booked: wide && on
    readonly property bool added: !!air && !!air.song
    readonly property bool timed: on && speed.tempo !== null
    // A song's badge stands beside its stars; a station has only this place for it. The badge
    // holds its last path a while, so it is asked, not the status.
    readonly property bool pathed: badge.path !== null
    // Which of the buttons below are there, in their order.
    readonly property var there: [hearted, true, booked, added, on, on, true, pathed, timed]
    readonly property int inOneRow: 3
    readonly property real gap: KanteStyle.unit(4)
    readonly property var places: arrange()

    // {at: [{x, y} by button], width, height}. Rows of equal length share their columns, a
    // shorter second row is centred.
    function arrange() {
        var used = []
        var at = []
        for (var i = 0; i < there.length; i++) {
            at.push({ x: 0, y: 0 })
            if (there[i] && children[i]) {
                used.push(i)
            }
        }
        var perRow = used.length > inOneRow ? Math.ceil(used.length / 2) : used.length
        var lines = [used.slice(0, perRow), used.slice(perRow)].filter(function (line) { return line.length > 0 })
        var even = lines.length > 1 && lines[1].length === perRow
        var tall = used.reduce(function (most, i) { return Math.max(most, children[i].height) }, 0)
        var cells = lines.map(function (line) {
            return line.map(function (i, column) {
                return even ? Math.max(children[lines[0][column]].width, children[lines[1][column]].width)
                            : children[i].width
            })
        })
        var spans = cells.map(function (row) {
            return row.reduce(function (sum, cell) { return sum + cell }, gap * (row.length - 1))
        })
        var width = Math.max.apply(null, spans.concat([0]))

        lines.forEach(function (line, row) {
            var x = (width - spans[row]) / 2
            line.forEach(function (i, column) {
                at[i] = { x: Math.round(x + (cells[row][column] - children[i].width) / 2),
                          y: Math.round(row * (tall + gap) + (tall - children[i].height) / 2) }
                x += cells[row][column] + gap
            })
        })
        return { at: at, width: width, height: lines.length * (tall + gap) - (lines.length > 0 ? gap : 0) }
    }

    implicitWidth: places.width
    implicitHeight: places.height
    Layout.minimumWidth: implicitWidth

    HeartButton {
        x: keys.places.at[0].x
        y: keys.places.at[0].y
        visible: keys.hearted
        app: keys.app
        item: keys.air ? keys.air.song : keys.song
    }
    KanteToolButton {
        objectName: "read"
        x: keys.places.at[1].x
        y: keys.places.at[1].y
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
        x: keys.places.at[2].x
        y: keys.places.at[2].y
        visible: keys.booked
        // A station has no booklet; an open one can still be closed.
        enabled: !keys.air || keys.bookletOpen
        display: QQC2.AbstractButton.IconOnly
        icon.name: "documentinfo"
        text: Lang.t("Beiheft", "Booklet")
        checked: keys.bookletOpen
        // `checked` only shows the mark, as on Klangzauber below.
        checkable: false
        icon.color: checked && !KanteStyle.themed ? KanteStyle.accentColor : "transparent"
        Accessible.description: checked ? Lang.t("Offen", "Open") : ""
        QQC2.ToolTip.text: KanteStyle.tipText(checked ? Lang.t("Beiheft schließen", "Close the booklet") : text)
        QQC2.ToolTip.visible: hovered
        onClicked: keys.bookletWanted()
    }
    // The station's song, once the library has it.
    AddButton {
        x: keys.places.at[3].x
        y: keys.places.at[3].y
        visible: keys.added
        app: keys.app
        songs: keys.added ? [keys.air.song] : []
    }
    KanteToolButton {
        id: magicKey
        objectName: "magic"
        x: keys.places.at[4].x
        y: keys.places.at[4].y
        visible: keys.on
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
        QQC2.ToolTip.visible: hovered && !keys.magicOpen
        onClicked: keys.magicWanted(magicKey)
    }
    SleepButton {
        id: sleeper
        x: keys.places.at[5].x
        y: keys.places.at[5].y
        visible: keys.on
        app: keys.app
        sleep: keys.sleep
        live: keys.air !== null
    }
    HeadphoneButton {
        x: keys.places.at[6].x
        y: keys.places.at[6].y
        app: keys.app
        status: keys.status
        onSetUp: keys.setUpWanted()
    }
    PathBadge {
        id: badge
        x: keys.places.at[7].x
        y: keys.places.at[7].y
        display: QQC2.AbstractButton.IconOnly
        app: keys.app
        status: keys.air ? keys.status : ({})
    }
    // As wide as its widest mark: nothing moves when the tempo changes.
    TempoButton {
        id: speed
        x: keys.places.at[8].x
        y: keys.places.at[8].y
        visible: keys.timed
        width: widest.implicitWidth
        height: widest.implicitHeight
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
