import QtQuick
import QtQuick.Layouts
import Kante
import "lang.js" as Lang

// An artist: the name and the albums.
ColumnLayout {
    id: view

    /** The KlangApp object. */
    property var app
    property string artistId
    signal back()
    signal albumPicked(string id)

    property var artist: ({ albums: [] })
    spacing: KanteStyle.unit(12)

    readonly property real margin: KanteStyle.unit(20)

    BackButton {
        Layout.leftMargin: view.margin
        onClicked: view.back()
    }
    KanteHeading {
        objectName: "name"
        Layout.fillWidth: true
        Layout.leftMargin: view.margin
        Layout.rightMargin: view.margin
        level: 2
        wrapMode: Text.Wrap
        text: view.artist.name || ""
        visible: text !== ""
    }
    Item {
        Layout.fillWidth: true
        Layout.fillHeight: true
        AlbumGrid {
            objectName: "albums"
            anchors.fill: parent
            app: view.app
            albums: view.artist.albums
            captionOf: function (album) { return album.year ? String(album.year) : "" }
            onPicked: function (id) { view.albumPicked(id) }
        }
        LoadState {
            id: load
            app: view.app
            emptyTitle: Lang.t("Keine Alben", "No albums")
            onFinished: function (kind, outcome) {
                if (outcome === "ok" || outcome === "empty") {
                    view.artist = JSON.parse(view.app.artist)
                }
            }
        }
    }
    Component.onCompleted: load.request = app.loadArtist(artistId)
}
