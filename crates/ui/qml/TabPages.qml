import QtQuick
import QtQuick.Controls as QQC2
import Kante

// A tab whose first page leads on: to an album, from there to its artist, and back.
//
//   home ──album──▶ AlbumView ──artist──▶ ArtistView ──album──▶ …
FocusScope {
    id: pages

    /** The KlangApp object. */
    property var app
    /** The first page. */
    property Component first
    /** The player is the page on top: only then the keys are its. */
    property bool onTop: true
    /** Songs were put on. */
    signal played()

    readonly property int depth: stack.depth

    function home() { stack.pop(null) }
    function back() {
        if (stack.depth > 1) {
            stack.pop()
        }
    }
    function openAlbum(id) { stack.push(albumPage, { albumId: id }) }
    function openArtist(id) { stack.push(artistPage, { artistId: id }) }

    QQC2.StackView {
        id: stack
        objectName: "pages"
        anchors.fill: parent
        clip: true
        initialItem: pages.first
    }

    Component {
        id: albumPage
        AlbumView {
            app: pages.app
            onBack: pages.back()
            onPlayed: pages.played()
            onArtistPicked: function (id) { pages.openArtist(id) }
        }
    }
    Component {
        id: artistPage
        ArtistView {
            app: pages.app
            onBack: pages.back()
            onAlbumPicked: function (id) { pages.openAlbum(id) }
        }
    }

    Shortcut {
        sequences: [StandardKey.Back]
        enabled: pages.onTop && pages.visible && pages.depth > 1
        onActivated: pages.back()
    }
}
