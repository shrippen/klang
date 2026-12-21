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
    // The server has no more.
    property bool whole: false
    readonly property int pageSize: 100
    readonly property int span: Rows.DECADE - 1
    spacing: KanteStyle.unit(12)

    readonly property real margin: KanteStyle.unit(20)

    // One page after the other, from where the list ends.
    function ask() { load.request = app.loadAlbums("years:" + from + ":" + (from + span), pageSize, albums.length) }
    function more() {
        if (!whole && load.phase === "ok") {
            ask()
        }
    }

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
            onEndNear: view.more()
        }
        LoadState {
            id: load
            app: view.app
            emptyTitle: Lang.t("Keine Alben", "No albums")
            onFinished: function (kind, outcome) {
                if (outcome === "ok") {
                    var page = JSON.parse(view.app.albums)
                    view.whole = page.length < view.pageSize
                    view.albums = view.albums.concat(page)
                    return
                }
                if (outcome === "empty") {
                    view.whole = true
                }
            }
        }
    }
    Component.onCompleted: ask()
}
