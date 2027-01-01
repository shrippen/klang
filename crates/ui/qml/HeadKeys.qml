import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import Kante
import "lang.js" as Lang
import "tempo.js" as Tempo

// The buttons beside the song's name in "Jetzt", what is used most first. More than three
// stand in rows of three at most, so the name keeps the room: two rows for a song, a third
// only for a station with more than six. The headphones' button
// (`HeadphoneButton.qml`) stands beside them, so the camera changes no row.
//
//   three (a station)     more (✦ Klangzauber)
//   [▤][✦][⏱]            [♥][▤][ⓘ]
//                         [✦][⏱][110 %]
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
    signal magicWanted(Item anchor)
    /** Klangzauber's popup is open: it says more than the tooltip. */
    property bool magicOpen: false
    /** The booklet is in sight. */
    property bool bookletOpen: false
    readonly property alias magicButton: magicKey
    /** Klangzauber's variant while one is heard, else "". */
    property string magic: ""

    // As the buttons below say when each is shown.
    readonly property bool hearted: !air || !!air.song
    readonly property bool booked: wide && on
    readonly property bool added: !!air && !!air.song
    readonly property bool timed: on && Tempo.of(status) !== null
    // A song's badge stands beside its stars; a station has only this place for it.
    readonly property bool pathed: !!air && !!status.path
    readonly property int shown: [true, hearted, booked, added, on, on, timed, pathed]
        .filter(function (one) { return one }).length
    readonly property int inOneRow: 3

    columns: shown > inOneRow ? Math.min(inOneRow, Math.ceil(shown / 2)) : shown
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
        visible: keys.added
        Layout.alignment: Qt.AlignCenter
        app: keys.app
        songs: keys.added ? [keys.air.song] : []
    }
    KanteToolButton {
        id: magicKey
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
        QQC2.ToolTip.visible: hovered && !keys.magicOpen
        onClicked: keys.magicWanted(magicKey)
    }
    SleepButton {
        id: sleeper
        visible: keys.on
        Layout.alignment: Qt.AlignCenter
        app: keys.app
        sleep: keys.sleep
        live: keys.air !== null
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
