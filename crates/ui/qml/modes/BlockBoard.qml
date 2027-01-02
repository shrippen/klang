import QtQuick
import QtQuick.Layouts
import Kante
import "../lang.js" as Lang
import ".."
import "../albums.js" as Albums
import "../time.js" as Time

// The bell board: the album rung, its songs and how far it is, when the silence comes, and
// the bell into the dark.
Rectangle {
    id: board

    /** The Block page. */
    required property var host
    /** Why the album could not be asked; empty: it could. */
    property string failed: ""

    readonly property var album: host.shown
    readonly property bool own: album !== null && host.rung !== null && host.rung.id === album.id
    // The song of the board that sounds or waits, -1: none.
    readonly property int current: {
        if (!album) {
            return -1
        }
        var id = host.song ? host.song.id : ""
        return album.songs.findIndex(function (s) { return s.id === id })
    }
    readonly property color ink: KanteStyle.stageTextColor
    readonly property color brass: "#c9a56a"
    readonly property color faded: Qt.rgba(ink.r, ink.g, ink.b, 0.62)
    readonly property int pad: KanteStyle.unit(14)
    // Too low for the cover, as on a narrow page before any ring.
    readonly property bool shut: album === null && height < KanteStyle.unit(160)

    // "5 songs · 19 min": how long the album takes.
    readonly property string takes: {
        if (!album) {
            return ""
        }
        var seconds = album.songs.reduce(function (sum, s) { return sum + (s.duration || 0) }, 0)
        return Lang.count(album.songs.length, host.t("Lied", "song"), host.t("Lieder", "songs")) + " · " + Albums.spell(seconds)
    }

    color: "#1c130f"

    Rectangle {
        anchors { fill: parent; margins: KanteStyle.unit(5) }
        color: "transparent"
        border.width: 1
        border.color: Qt.rgba(board.brass.r, board.brass.g, board.brass.b, 0.55)
    }

    ColumnLayout {
        anchors { fill: parent; margins: board.pad }
        spacing: KanteStyle.unit(8)

        Text {
            textFormat: Text.PlainText
            visible: !board.shut
            Layout.fillWidth: true
            text: board.host.t("KLINGELBRETT", "BELL BOARD")
            color: board.brass
            font.family: KanteStyle.smallFont.family
            font.pixelSize: KanteStyle.unit(12)
            font.letterSpacing: KanteStyle.unit(3)
            font.bold: true
        }

        Text {
            visible: board.album === null || board.failed !== ""
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: board.failed !== "" ? board.failed
                : board.host.t("Klingle an einem Fenster: Die Platte läuft ganz, der Reihe nach, dann ist Stille.",
                               "Ring at a window: the record plays whole, in order, then there is silence.")
            color: board.ink
            font: KanteStyle.defaultFont
        }

        RowLayout {
            visible: board.album !== null
            Layout.fillWidth: true
            spacing: KanteStyle.unit(12)

            Cover {
                Layout.preferredWidth: KanteStyle.unit(board.host.narrow ? 76 : 104)
                Layout.preferredHeight: Layout.preferredWidth
                Layout.alignment: Qt.AlignTop
                app: board.host.app
                art: board.album ? board.album.cover || null : null
                pixels: 300
            }
            ColumnLayout {
                objectName: "boardAlbum"
                readonly property string text: board.album ? board.album.name + ", " + board.album.artist : ""
                Layout.fillWidth: true
                spacing: KanteStyle.unit(2)

                Repeater {
                    model: board.album ? [board.album.name, board.album.artist,
                        board.host.yearText(board.album) + " · " + board.takes, board.host.agoText(board.album)] : []
                    delegate: Text {
                        required property string modelData
                        required property int index
                        Layout.fillWidth: true
                        text: modelData
                        textFormat: Text.PlainText
                        wrapMode: index === 0 ? Text.Wrap : Text.NoWrap
                        maximumLineCount: 2
                        elide: Text.ElideRight
                        color: index < 2 ? board.ink : board.faded
                        font.family: KanteStyle.defaultFont.family
                        font.pixelSize: KanteStyle.unit(index === 0 ? 17 : 12)
                        font.bold: index === 0
                    }
                }
            }
        }

        // When the silence comes; after the album, only that.
        Text {
            textFormat: Text.PlainText
            objectName: "boardStatus"
            visible: text !== ""
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            text: board.host.statusText()
            color: board.host.silent && board.own ? board.ink : KanteStyle.stageLabelColor("yellow")
            font.family: KanteStyle.defaultFont.family
            font.pixelSize: KanteStyle.unit(board.host.silent && board.own ? 30 : 14)
        }

        KanteListView {
            id: list
            visible: board.album !== null
            Layout.fillWidth: true
            Layout.fillHeight: true
            model: board.album ? board.album.songs : []
            Wheel { target: list }
            // The song playing stays in sight.
            readonly property int at: board.current
            onAtChanged: {
                if (at >= 0) {
                    positionViewAtIndex(at, ListView.Contain)
                }
            }

            delegate: Item {
                id: row
                required property var modelData
                required property int index
                readonly property bool now: index === board.current
                readonly property bool done: board.own && (board.host.silent || (board.current >= 0 && index < board.current))
                objectName: "song-" + index
                width: list.rowWidth
                height: KanteStyle.unit(34)
                activeFocusOnTab: true
                Accessible.role: Accessible.Button
                Accessible.name: (index + 1) + ", " + modelData.title + ", " + Time.clock(modelData.duration)
                    + (now ? board.host.t(", läuft", ", playing") : done ? board.host.t(", gehört", ", heard") : "")
                Accessible.onPressAction: board.host.pick(index)
                Keys.onReturnPressed: board.host.pick(index)
                Keys.onEnterPressed: board.host.pick(index)
                Keys.onSpacePressed: board.host.pick(index)

                Rectangle {
                    anchors.fill: parent
                    color: board.ink
                    opacity: over.hovered ? 0.09 : row.now ? 0.05 : 0
                }
                Rectangle {
                    anchors.fill: parent
                    visible: row.activeFocus
                    color: "transparent"
                    border.width: KanteStyle.unit(2)
                    border.color: "#fff6e0"
                }
                RowLayout {
                    anchors { fill: parent; leftMargin: KanteStyle.unit(4); rightMargin: KanteStyle.unit(10) }
                    spacing: KanteStyle.unit(8)

                    // The lamp of the song: burning, spent or to come.
                    Rectangle {
                        Layout.preferredWidth: KanteStyle.unit(9)
                        Layout.preferredHeight: KanteStyle.unit(9)
                        color: row.now ? KanteStyle.stageLabelColor("yellow") : row.done ? board.brass : "transparent"
                        border.width: row.now || row.done ? 0 : 1
                        border.color: board.faded
                    }
                    Text {
                        Layout.fillWidth: true
                        text: row.modelData.title
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        color: row.done ? board.faded : board.ink
                        font: KanteStyle.defaultFont
                    }
                    Text {
                        textFormat: Text.PlainText
                        text: Time.clock(row.modelData.duration)
                        color: board.faded
                        font: KanteStyle.smallFont
                    }
                }
                // How far the song is.
                Rectangle {
                    objectName: "songBar"
                    // No song sounds, no place in one: a station's seconds are none.
                    visible: row.now && board.host.song !== null
                    anchors.bottom: parent.bottom
                    width: parent.width * Math.min(1, (board.host.status.position || 0) / (board.host.status.length || 1))
                    height: KanteStyle.unit(2)
                    color: KanteStyle.stageLabelColor("yellow")
                }
                HoverHandler {
                    id: over
                    cursorShape: Qt.PointingHandCursor
                }
                TapHandler { onTapped: board.host.pick(row.index) }
            }
        }

        Item {
            visible: board.album === null
            Layout.fillHeight: true
        }

        KanteOverlayButton {
            objectName: "dark"
            Layout.alignment: Qt.AlignHCenter
            text: board.host.t("Ab ins Dunkle", "Somewhere dark")
            Accessible.description: board.host.t("Klingelt bei einem lange nicht gehörten Album.",
                                                 "Rings at an album not heard for long.")
            onClicked: board.host.intoTheDark()
        }
    }
}
