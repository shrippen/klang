import QtQuick
import QtQuick.Controls as QQC2
import Kante

// A tab whose first page leads on: to an album or a playlist, from there to its artist, and back. A song's
// booklet leads to artists, its album and its decade, "Looking back" to artists and albums.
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
    function openPlaylist(id) { stack.push(playlistPage, { playlistId: id }) }
    function openBooklet(song) { stack.push(bookletPage, { song: song }) }
    function openDecade(from) { stack.push(decadePage, { from: from }) }
    function openLookBack() { stack.push(lookBackPage) }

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
            onPlayed: pages.played()
            onAlbumPicked: function (id) { pages.openAlbum(id) }
            onArtistPicked: function (id) { pages.openArtist(id) }
        }
    }

    Component {
        id: playlistPage
        PlaylistView {
            app: pages.app
            onBack: pages.back()
            onPlayed: pages.played()
        }
    }
    Component {
        id: bookletPage
        Booklet {
            app: pages.app
            onBack: pages.back()
            onArtistPicked: function (id) { pages.openArtist(id) }
            onAlbumPicked: function (id) { pages.openAlbum(id) }
            onDecadePicked: function (from) { pages.openDecade(from) }
        }
    }
    Component {
        id: decadePage
        DecadeView {
            app: pages.app
            onBack: pages.back()
            onAlbumPicked: function (id) { pages.openAlbum(id) }
        }
    }

    Component {
        id: lookBackPage
        LookBack {
            objectName: "lookBack"
            app: pages.app
            onTop: pages.onTop && pages.visible
            onBack: pages.back()
            onPlayed: pages.played()
            onAlbumPicked: function (id) { pages.openAlbum(id) }
            onArtistPicked: function (id) { pages.openArtist(id) }
        }
    }

    Shortcut {
        sequences: [StandardKey.Back]
        enabled: pages.onTop && pages.visible && pages.depth > 1
        onActivated: pages.back()
    }
}
