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
    /** The booklet on top, else null. */
    readonly property Item bookletOnTop: stack.currentItem && stack.currentItem.objectName === "bookletPage"
        ? stack.currentItem : null

    function home() {
        var go = function () { stack.pop(null) }
        // A page with changes not saved asks first, wherever it lies in the stack.
        var editing = stack.find(function (page) { return page.holds !== undefined })
        if (!editing || !editing.holds(go)) {
            go()
        }
    }
    function back() {
        if (stack.depth <= 1) {
            return
        }
        var go = function () { stack.pop() }
        var top = stack.currentItem
        if (top.holds === undefined || !top.holds(go)) {
            go()
        }
    }
    function openAlbum(id) { stack.push(albumPage, { albumId: id }) }
    function openArtist(id) { stack.push(artistPage, { artistId: id }) }
    function openPlaylist(id) { stack.push(playlistPage, { playlistId: id }) }
    function openRules(id) { stack.push(rulesPage, { playlistId: id }) }
    function hasBooklet() { return lowBooklet() !== null }
    // Never a second booklet: the one open comes back to the top, with this song's.
    function openBooklet(song) {
        var open = lowBooklet()
        if (!open) {
            stack.push(bookletPage, { song: song })
            return
        }
        if (stack.currentItem !== open) {
            stack.pop(open)
        }
        open.song = song
    }
    function lowBooklet() {
        return stack.find(function (page) { return page.objectName === "bookletPage" })
    }
    function openDecade(from) { stack.push(decadePage, { from: from }) }
    function openLookBack() { stack.push(lookBackPage) }
    function openDiary() { stack.push(diaryPage) }
    function openMix() { stack.push(mixPage) }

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
            id: opened
            app: pages.app
            onBack: pages.back()
            onPlayed: pages.played()
            onRulesWanted: pages.openRules(opened.playlistId)
        }
    }
    Component {
        id: rulesPage
        PlaylistRules {
            id: editor
            app: pages.app
            onBack: pages.back()
            // The page below shows the list as the server fills it now. The editor may have
            // been left while its answer was on the way.
            onSaved: {
                if (stack.currentItem === editor) {
                    stack.pop()
                }
                if (stack.currentItem.reload !== undefined) {
                    stack.currentItem.reload()
                }
            }
        }
    }
    Component {
        id: bookletPage
        Booklet {
            objectName: "bookletPage"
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
            onDiaryWanted: pages.openDiary()
        }
    }

    Component {
        id: diaryPage
        Diary {
            objectName: "diaryPage"
            app: pages.app
            onTop: pages.onTop && pages.visible
            onBack: pages.back()
            onPlayed: pages.played()
        }
    }

    Component {
        id: mixPage
        MixPage {
            objectName: "mixPage"
            app: pages.app
            onTop: pages.onTop && pages.visible
            onBack: pages.back()
            onPlayed: pages.played()
            Component.onCompleted: Qt.callLater(focusFirst)
        }
    }

    Shortcut {
        sequences: [StandardKey.Back]
        enabled: pages.onTop && pages.visible && pages.depth > 1
        onActivated: pages.back()
    }
}
