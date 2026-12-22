import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "albums.js" as Albums
import "comingqueue.js" as Coming

// A playlist: cover, name, comment and its songs in order. A tap on a song plays the list from
// there. The person cannot change it here.
Item {
    id: view

    /** The KlangApp object. */
    property var app
    property string playlistId
    signal back()
    signal played()

    property var playlist: ({ songs: [] })
    readonly property bool loaded: playlist.songs.length > 0

    function playFrom(index) {
        app.playFrom(Albums.ids(playlist.songs), index, "next")
        played()
    }

    QtObject {
        id: sizes
        readonly property real margin: KanteStyle.unit(20)
        readonly property real cover: KanteStyle.unit(130)
        readonly property int coverPixels: 300
    }

    ListView {
        id: list
        objectName: "songs"
        anchors.fill: parent
        clip: true
        leftMargin: sizes.margin
        rightMargin: sizes.margin
        readonly property real inner: width - leftMargin - rightMargin
        QQC2.ScrollBar.vertical: QQC2.ScrollBar {}

        model: view.playlist.songs
        header: Head { width: list.inner }
        delegate: KanteListRow {
            id: row
            required property int index
            required property var modelData
            objectName: "song"
            width: list.inner
            text: modelData.title
            subtitle: modelData.artist
            meta: Coming.clock(modelData.duration)
            onClicked: view.playFrom(index)
            trailing: Row {
                HeartButton {
                    app: view.app
                    item: row.modelData
                }
                AddButton {
                    app: view.app
                    songs: [row.modelData]
                }
                PlaylistButton {
                    app: view.app
                    songs: [row.modelData]
                }
            }
        }
    }

    LoadState {
        id: load
        app: view.app
        emptyTitle: Lang.t("Die Playlist ist leer", "The playlist is empty")
        emptyText: Lang.t("Es sind keine Songs darin.", "There are no songs in it.")
        onFinished: function (kind, outcome) {
            if (outcome === "ok") {
                view.playlist = JSON.parse(view.app.playlist)
            }
        }
    }
    Component.onCompleted: load.request = app.loadPlaylist(playlistId)

    component Head: ColumnLayout {
        spacing: KanteStyle.unit(12)
        BackButton { onClicked: view.back() }
        RowLayout {
            visible: view.loaded
            Layout.fillWidth: true
            spacing: KanteStyle.unit(14)
            Cover {
                Layout.preferredWidth: sizes.cover
                Layout.preferredHeight: sizes.cover
                Layout.alignment: Qt.AlignTop
                app: view.app
                art: view.playlist.cover || null
                pixels: sizes.coverPixels
                cut: KanteStyle.chamfer * 2
            }
            ColumnLayout {
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignTop
                spacing: KanteStyle.unit(4)
                KanteHeading {
                    objectName: "name"
                    Layout.fillWidth: true
                    level: 2
                    wrapMode: Text.Wrap
                    maximumLineCount: 4
                    elide: Text.ElideRight
                    text: view.playlist.name || ""
                }
                QQC2.Label {
                    objectName: "comment"
                    Layout.fillWidth: true
                    visible: text !== ""
                    wrapMode: Text.Wrap
                    text: view.playlist.comment || ""
                }
                QQC2.Label {
                    objectName: "facts"
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    text: [view.playlist.owner, Albums.spell(view.playlist.duration || 0)]
                        .filter(function (fact) { return !!fact }).join(", ")
                    color: KanteStyle.mutedTextColor
                }
            }
        }
        RowLayout {
            visible: view.loaded
            Layout.bottomMargin: KanteStyle.unit(8)
            spacing: KanteStyle.unit(8)
            KanteButton {
                objectName: "playAll"
                emphasis: KanteButton.Emphasis.Primary
                text: Lang.t("Abspielen", "Play")
                onClicked: view.playFrom(0)
            }
            AddButton {
                objectName: "addAll"
                app: view.app
                songs: view.playlist.songs
            }
            PlaylistButton {
                objectName: "playlistAll"
                app: view.app
                songs: view.playlist.songs
            }
        }
    }
}
