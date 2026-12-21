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
    signal played()

    property var artist: ({ albums: [] })
    spacing: KanteStyle.unit(12)

    readonly property real margin: KanteStyle.unit(20)

    BackButton {
        Layout.leftMargin: view.margin
        onClicked: view.back()
    }
    RowLayout {
        Layout.fillWidth: true
        Layout.leftMargin: view.margin
        Layout.rightMargin: view.margin
        spacing: KanteStyle.unit(8)
        KanteHeading {
            objectName: "name"
            Layout.fillWidth: true
            level: 2
            wrapMode: Text.Wrap
            text: view.artist.name || ""
            visible: text !== ""
        }
        StarPicker {
            objectName: "artistStars"
            visible: !!view.artist.id
            app: view.app
            what: "artist"
            item: view.artist
        }
        RadioButton {
            objectName: "artistRadio"
            enabled: !!view.artist.id
            app: view.app
            what: "artist"
            itemId: view.artistId
            onStarted: view.played()
        }
        HeartButton {
            objectName: "artistHeart"
            visible: !!view.artist.id
            app: view.app
            what: "artist"
            item: view.artist
        }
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
