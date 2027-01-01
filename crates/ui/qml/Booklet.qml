import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "booklet.js" as Rows
import "soundpath.js" as Sound
import "lang.js" as Lang

// The booklet of a song: who made it, every name a link to more of theirs.
//
//   ‹ Back
//   Title
//   ARTISTS      Ada Quill  Bo Vale
//   ALBUM        Neon
//   PRODUCER     Cy Moss
//   YEAR         2019  2010s
//   SOUND PATH   file, loudness and, for the song playing, what klang does and where it goes
Item {
    id: view

    /** The KlangApp object. */
    property var app
    /** The song as the app lists it. */
    property var song: ({})
    signal back()
    signal artistPicked(string id)
    signal albumPicked(string id)
    signal decadePicked(int from)

    readonly property var rows: Rows.rows(song)
    // The sound path, set only when it changes: the status comes ten times a second and a new
    // list would rebuild the steps.
    property var path: []

    function refresh() {
        var status = app ? JSON.parse(app.status) : {}
        var settings = app ? JSON.parse(app.settings) : {}
        var playing = !!status.song && !!song && status.song.id === song.id
        var next = Sound.path(song, settings, status, playing)
        if (JSON.stringify(next) !== JSON.stringify(path)) {
            path = next
        }
    }
    // Another song's booklet starts at its top.
    onSongChanged: {
        scroll.contentY = 0
        refresh()
    }
    onAppChanged: refresh()
    Component.onCompleted: refresh()
    Connections {
        target: view.app
        function onStatusChanged() { view.refresh() }
        function onSettingsChanged() { view.refresh() }
    }

    function open(item) {
        if (item.kind === "artist") {
            artistPicked(item.id)
        } else if (item.kind === "album") {
            albumPicked(item.id)
        } else if (item.kind === "decade") {
            decadePicked(parseInt(item.id))
        }
    }

    readonly property real margin: KanteStyle.unit(20)

    Flickable {
        id: scroll
        anchors.fill: parent
        clip: true
        contentWidth: width
        contentHeight: column.implicitHeight + 2 * view.margin
        QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
        Wheel { target: scroll }

        ColumnLayout {
            id: column
            x: view.margin
            width: parent.width - 2 * view.margin
            spacing: KanteStyle.unit(12)

            BackButton { onClicked: view.back() }
            KanteHeading {
                objectName: "title"
                Layout.fillWidth: true
                level: 2
                wrapMode: Text.Wrap
                text: view.song.title || ""
            }
            Repeater {
                model: view.rows
                delegate: CreditRow {
                    required property var modelData
                    entry: modelData
                    Layout.fillWidth: true
                    onPicked: function (item) { view.open(item) }
                }
            }
            KanteSectionLabel {
                objectName: "soundPath"
                Layout.fillWidth: true
                Layout.topMargin: KanteStyle.unit(8)
                visible: view.path.length > 0
                text: Lang.t("Klangweg", "Sound path")
                rule: true
            }
            Repeater {
                model: view.path
                delegate: ColumnLayout {
                    id: step
                    required property var modelData
                    objectName: "step " + modelData.key
                    Layout.fillWidth: true
                    spacing: KanteStyle.unit(2)

                    KanteSectionLabel {
                        Layout.fillWidth: true
                        text: step.modelData.label
                    }
                    QQC2.Label {
                        textFormat: Text.PlainText
                        objectName: "text"
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        text: step.modelData.text
                    }
                }
            }
        }
    }
}
