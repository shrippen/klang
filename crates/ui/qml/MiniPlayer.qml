import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "comingqueue.js" as Coming
import "radio.js" as Radio
import "tempo.js" as Tempo
import "connection.js" as Connection

// The miniplayer's card, as high as what it holds. While a song is on it keeps that height:
// room is held for two title lines, the sleep timer stands beside its button, and trouble
// lies over the card.
//
//   ┌──────────────────────────╲
//   │ cover  title, artist     │
//   │        ♥ ⏱               │
//   │ ──●───────────────────── │
//   │       |◀   ▶   ▶|        │
//   │      mute ──●──          │
//   │    [ Open the window ]   │
//   └──────────────────────────┘
//
// An internet radio stands where the song would, with its state under the title and the way
// back to the queue above "Open the window".
Item {
    id: mini

    /** The KlangApp object. */
    property var app
    /** MilkdropState. */
    property var milk: null
    /** The big window shows Milkdrop: so does the cover's place here. */
    readonly property bool milky: !!milk && milk.visual === "milkdrop" && milk.hintSeen
    /** The window with it can be seen. */
    property bool seen: true
    /** The big window is asked for. */
    signal openAsked()
    /** The same, at the headphones' settings. */
    signal headphonesAsked()

    readonly property var status: app ? JSON.parse(app.status) : ({})
    readonly property var queue: app ? JSON.parse(app.queue) : ({})
    readonly property var heard: Coming.heard(status, queue)
    /** The song shown: the one heard, held over a short moment without any. */
    property var song: null
    /** The internet radio that is on, or null. */
    // Not from `heard`: a change of it calls `follow`, which changes what `on` reads.
    readonly property var air: status.onAir || null
    /** Something is shown: a song or an internet radio. */
    // `heard` too: as a song takes a station's place, `song` follows later, and in between
    // what hangs on this would be made anew.
    readonly property bool on: !!heard.song || !!heard.air || song !== null
    readonly property var art: air ? air.cover : song ? song.cover || null : null
    /** Its picture is there, or it has none. */
    readonly property bool pictured: !art || cover.shown

    implicitWidth: KanteStyle.unit(300)
    implicitHeight: Math.max(parts.implicitHeight + 2 * sizes.margin,
        trouble.visible ? trouble.implicitHeight + 2 * trouble.anchors.margins : 0)

    function follow() {
        if (heard.song || heard.air) {
            gap.stop()
            song = heard.song
        } else if (!gap.running) {
            gap.start()
        }
    }
    onHeardChanged: follow()
    Component.onCompleted: song = heard.song

    // Between two songs there may be none for a moment: the card must not flicker.
    Timer {
        id: gap
        interval: 600
        onTriggered: mini.song = null
    }

    KanteScope { target: mini }

    QtObject {
        id: sizes
        readonly property real margin: KanteStyle.unit(16)
        readonly property real gap: KanteStyle.unit(10)
        readonly property real cover: KanteStyle.unit(96)
        // As large as the everyday player's, so one picture serves both.
        readonly property int coverPixels: 600
        // The volume row's part of the card's width.
        readonly property real volumeShare: 0.7
    }

    KantePolygon {
        anchors.fill: parent
        cutTopRight: KanteStyle.chamfer * 2
        fillColor: KanteStyle.dialogColor
        strokeColor: KanteStyle.frameColor
        strokeWidth: 1
    }

    TroubleMessage {
        id: trouble
        app: mini.app
    }

    ColumnLayout {
        id: parts
        x: sizes.margin
        y: sizes.margin
        width: mini.width - 2 * sizes.margin
        spacing: sizes.gap

        RowLayout {
            visible: mini.on
            Layout.fillWidth: true
            spacing: sizes.gap

            Item {
                Layout.preferredWidth: sizes.cover
                Layout.preferredHeight: sizes.cover
                Cover {
                    id: cover
                    objectName: "cover"
                    anchors.fill: parent
                    visible: !mini.milky
                    app: mini.app
                    art: mini.art
                    note: mini.air ? Radio.ICON : "media-album-cover"
                    pixels: sizes.coverPixels
                    // The card fades in as a whole.
                    fades: mini.seen
                }
                Loader {
                    anchors.fill: parent
                    active: mini.milky && mini.on
                    sourceComponent: MilkdropDisplay {
                        objectName: "milkdropDisplay"
                        role: MilkdropDisplay.Role.Mini
                        app: mini.app
                        milk: mini.milk
                        inSight: mini.seen
                        live: mini.heard.running
                        songId: mini.heard.sounding && mini.song ? mini.song.id : ""
                        art: mini.art
                        air: mini.air
                        position: mini.heard.position
                    }
                }
            }
            ColumnLayout {
                Layout.fillWidth: true
                NowLine {
                    objectName: "nowLine"
                    Layout.fillWidth: true
                    status: ({ song: mini.air ? Radio.line(mini.air) : mini.song })
                    titleLines: 2
                    holdTitleLines: true
                }
                RowLayout {
                    HeartButton {
                        visible: !mini.air || !!mini.air.song
                        app: mini.app
                        item: mini.air ? mini.air.song : mini.song
                    }
                    AddButton {
                        visible: !!mini.air && !!mini.air.song
                        app: mini.app
                        songs: mini.air && mini.air.song ? [mini.air.song] : []
                    }
                    SleepButton {
                        id: sleepButton
                        app: mini.app
                        sleep: mini.status.sleep || ({ kind: "off", left: null })
                        live: mini.air !== null
                    }
                    QQC2.Label {
                        textFormat: Text.PlainText
                        objectName: "sleepText"
                        visible: text !== ""
                        Layout.fillWidth: true
                        text: sleepButton.waitsShort
                        font: KanteStyle.labelFont()
                        color: KanteStyle.mutedTextColor
                        elide: Text.ElideRight
                    }
                }
            }
        }
        AirLine {
            visible: mini.air !== null
            Layout.fillWidth: true
            app: mini.app
            air: mini.air
        }
        Seek {
            visible: mini.on
            Layout.fillWidth: true
            app: mini.app
            position: mini.air ? mini.heard.listened : mini.heard.position
            length: mini.air ? 0 : mini.heard.length
            playable: mini.heard.sounding
            live: mini.air !== null
            air: mini.air
        }
        Controls {
            visible: mini.on
            Layout.alignment: Qt.AlignHCenter
            app: mini.app
            running: mini.heard.running
            live: mini.air !== null
            waiting: mini.status.skipWaits === true
        }
        VolumeRow {
            visible: mini.on
            Layout.alignment: Qt.AlignHCenter
            Layout.preferredWidth: parts.width * sizes.volumeShare
            app: mini.app
        }
        LeaveLiveButton {
            visible: mini.air !== null
            Layout.alignment: Qt.AlignHCenter
            app: mini.app
        }
        QQC2.Label {
            textFormat: Text.PlainText
            objectName: "nothing"
            visible: !mini.on
            Layout.fillWidth: true
            Layout.topMargin: sizes.gap
            Layout.bottomMargin: sizes.gap
            horizontalAlignment: Text.AlignHCenter
            text: KanteStyle.caps(mini.app && Connection.noServer(mini.app.connection)
                ? Lang.t("Noch kein Server", "No server yet") : Lang.t("Nichts aufgelegt", "Nothing on"), font)
            font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.4)
            wrapMode: Text.WordWrap
        }
        // The tempo's mark stands at the end of this row, the only one with room for it: beside
        // the sleep timer's button it left none for the time left. The headphones' button stands at
        // its start.
        Item {
            Layout.fillWidth: true
            implicitHeight: open.implicitHeight
            HeadphoneButton {
                anchors { left: parent.left; verticalCenter: parent.verticalCenter }
                app: mini.app
                status: mini.status
                onSetUp: mini.headphonesAsked()
            }
            KanteButton {
                id: open
                objectName: "open"
                anchors.centerIn: parent
                text: Lang.t("Fenster öffnen", "Open the window")
                icon.name: "window-new"
                onClicked: mini.openAsked()
            }
            TempoButton {
                anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                visible: mini.on && marked
                app: mini.app
                tempo: Tempo.of(mini.status)
                tap: TempoButton.Tap.Resets
            }
        }
    }
}
