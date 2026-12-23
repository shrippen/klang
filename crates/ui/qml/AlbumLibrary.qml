import QtQuick
import "albumfilter.js" as Filter
import "lang.js" as Lang

// The whole library for the filters, read once in pages and kept; asked anew when it is old or
// the server changed. As a LoadState it shows only why a read failed.
LoadState {
    id: library

    /** As `Filter.prepare` reads it; null until it is all there. */
    property var albums: null
    /** Albums read so far by the running load. */
    property int read: 0
    /** Someone looks at it: another server's library is then read at once. */
    property bool needed: false
    property int staleMs: 5 * 60 * 1000

    // The most one request brings.
    readonly property int pageSize: 500
    property var pages: []
    property int offset: 0
    property double readAt: 0
    // The server is being checked again.
    property bool moving: false

    failedTitle: Lang.t("Alben nicht gelesen", "Albums not read")

    function load() {
        pages = []
        offset = 0
        read = 0
        ask()
    }
    function ask() { request = app.loadAlbums("name", pageSize, offset) }
    // Read it if there is none, or anew if it is old; what is there stays until then.
    function want() {
        if (!running && (albums === null || Date.now() - readAt > staleMs)) {
            load()
        }
    }
    function stop() {
        request = 0
        pages = []
    }

    // While the order shifts an album may come twice.
    function take(page) {
        var known = new Set(pages.map(function (album) { return album.id }))
        pages = pages.concat(page.filter(function (album) { return !known.has(album.id) }))
        offset += page.length
        read = pages.length
    }

    onFinished: function (kind, outcome) {
        if (outcome === "failed") {
            return
        }
        var page = outcome === "ok" ? JSON.parse(app.albums) : []
        take(page)
        if (page.length === pageSize) {
            ask()
            return
        }
        readAt = Date.now()
        albums = Filter.prepare(pages)
        pages = []
    }

    Connections {
        target: library.app
        function onConnectionChanged() {
            var state = (JSON.parse(library.app.connection).navidrome || {}).state
            if (state === "checking") {
                library.moving = true
                library.stop()
                library.albums = null
                return
            }
            if (library.moving && library.needed) {
                library.load()
            }
            library.moving = false
        }
    }
}
