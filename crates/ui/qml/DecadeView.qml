import QtQuick
import QtQuick.Layouts
import Kante
import "lang.js" as Lang
import "booklet.js" as Rows

// The albums of a decade.
ColumnLayout {
    id: view

    /** The KlangApp object. */
    property var app
    /** The first year of the decade. */
    property int from: 0
    signal back()
    signal albumPicked(string id)

    property var albums: []
    readonly property int pageSize: 100
    readonly property int span: Rows.DECADE - 1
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
        text: Rows.decadeName(view.from)
    }
    Item {
        Layout.fillWidth: true
        Layout.fillHeight: true
        AlbumGrid {
            objectName: "albums"
            anchors.fill: parent
            app: view.app
            albums: view.albums
            captionOf: function (album) { return album.year ? String(album.year) : album.artist }
            onPicked: function (id) { view.albumPicked(id) }
        }
        LoadState {
            id: load
            app: view.app
            emptyTitle: Lang.t("Keine Alben", "No albums")
            onFinished: function (kind, outcome) {
                if (outcome === "ok") {
                    view.albums = JSON.parse(view.app.albums)
                }
            }
        }
    }
    Component.onCompleted: load.request = app.loadAlbums("years:" + from + ":" + (from + span), pageSize, 0)
}
