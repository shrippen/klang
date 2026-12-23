import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "comingqueue.js" as Coming

// The miniplayer's card, as high as what it holds.
//
//   ┌──────────────────────────╲
//   │ cover  title, artist     │
//   │        ♥ ⏱               │
//   │ ──●───────────────────── │
//   │       |◀   ▶   ▶|        │
//   │      mute ──●──          │
//   │    [ Open the window ]   │
//   └──────────────────────────┘
Item {
    id: mini

    /** The KlangApp object. */
    property var app
    /** The big window is asked for. */
    signal openAsked()

    readonly property var status: app ? JSON.parse(app.status) : ({})
    readonly property var queue: app ? JSON.parse(app.queue) : ({})
    readonly property var heard: Coming.heard(status, queue)
    readonly property var song: heard.song

    implicitWidth: KanteStyle.unit(300)
    implicitHeight: notice.height + parts.implicitHeight + 2 * sizes.margin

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

    // Trouble takes room of its own, above the rest.
    Item {
        id: notice
        width: parent.width
        height: trouble.visible ? trouble.implicitHeight + 2 * trouble.anchors.margins : 0

        TroubleMessage {
            id: trouble
            app: mini.app
        }
    }

    ColumnLayout {
        id: parts
        x: sizes.margin
        y: notice.height + sizes.margin
        width: mini.width - 2 * sizes.margin
        spacing: sizes.gap

        RowLayout {
            visible: mini.song !== null
            Layout.fillWidth: true
            spacing: sizes.gap

            Cover {
                objectName: "cover"
                Layout.preferredWidth: sizes.cover
                Layout.preferredHeight: sizes.cover
                app: mini.app
                art: mini.song ? mini.song.cover || null : null
                pixels: sizes.coverPixels
            }
            ColumnLayout {
                Layout.fillWidth: true
                NowLine {
                    Layout.fillWidth: true
                    status: ({ song: mini.song })
                    titleLines: 2
                }
                RowLayout {
                    HeartButton {
                        app: mini.app
                        item: mini.song
                    }
                    SleepButton {
                        id: sleepButton
                        app: mini.app
                        sleep: mini.status.sleep || ({ kind: "off", left: null })
                    }
                }
            }
        }
        Seek {
            visible: mini.song !== null
            Layout.fillWidth: true
            app: mini.app
            position: mini.heard.position
            length: mini.heard.length
            playable: mini.heard.sounding
        }
        Controls {
            visible: mini.song !== null
            Layout.alignment: Qt.AlignHCenter
            app: mini.app
            running: mini.heard.running
        }
        VolumeRow {
            visible: mini.song !== null
            Layout.alignment: Qt.AlignHCenter
            Layout.preferredWidth: parts.width * sizes.volumeShare
            app: mini.app
        }
        QQC2.Label {
            objectName: "sleepText"
            visible: mini.song !== null && sleepButton.waitsFor !== ""
            Layout.alignment: Qt.AlignHCenter
            text: sleepButton.waitsFor
            font: KanteStyle.labelFont()
            color: KanteStyle.mutedTextColor
        }
        QQC2.Label {
            objectName: "nothing"
            visible: mini.song === null
            Layout.fillWidth: true
            Layout.topMargin: sizes.gap
            Layout.bottomMargin: sizes.gap
            horizontalAlignment: Text.AlignHCenter
            text: KanteStyle.caps(Lang.t("Nichts aufgelegt", "Nothing on"), font)
            font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.4)
            wrapMode: Text.WordWrap
        }
        KanteButton {
            objectName: "open"
            Layout.alignment: Qt.AlignHCenter
            text: Lang.t("Fenster öffnen", "Open the window")
            icon.name: "window-new"
            onClicked: mini.openAsked()
        }
    }
}
