import QtQuick
import QtTest

// Playlists: the section on the start, the page a tap opens, and what its buttons ask for.
Item {
    id: root
    width: 700
    height: 700

    TestCase {
        name: "Playlists"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component startMaker: Qt.createComponent(Qt.resolvedUrl("../StartView.qml"))
        property Component viewMaker: Qt.createComponent(Qt.resolvedUrl("../PlaylistView.qml"))
        property Component pagesMaker: Qt.createComponent(Qt.resolvedUrl("../TabPages.qml"))

        property Component blank: Component { Item {} }

        function song(id) {
            return { id: id, title: "Song " + id, artist: "Ada", duration: 100, cover: null }
        }
        function lists() {
            return [
                { id: "p1", name: "Night drives", comment: "For the road", count: 2, duration: 300, cover: null, readonly: false },
                { id: "p2", name: "Most played", comment: "", count: 50, duration: 9000, cover: null, readonly: true }
            ]
        }
        function opened() {
            var app = createTemporaryObject(fakeMaker, root, { status: JSON.stringify({ song: null }) })
            var view = createTemporaryObject(viewMaker, root, { app: app, playlistId: "p1", width: root.width, height: root.height })
            verify(view, viewMaker.errorString())
            var one = lists()[0]
            one.songs = [song("a"), song("b"), song("c")]
            app.playlist = JSON.stringify(one)
            app.end("playlist", "ok")
            return { app: app, view: view }
        }
        function last(app) {
            var call = app.calls[app.calls.length - 1]
            return call ? call.kind + " " + call.args.join(" ") : ""
        }

        function test_the_section_is_hidden_while_there_are_none() {
            var app = createTemporaryObject(fakeMaker, root, { status: JSON.stringify({ song: null }) })
            var start = createTemporaryObject(startMaker, root, { app: app, width: root.width, height: root.height })
            verify(start, startMaker.errorString())
            compare(app.count("playlists"), 1)
            compare(findChild(start, "playlist"), null)

            app.playlists = "[]"
            app.end("playlists", "ok")
            compare(findChild(start, "playlist"), null)

            app.playlists = JSON.stringify(lists())
            app.end("playlists", "ok")
            verify(findChild(start, "playlist"))
        }

        function test_a_failed_load_shows_no_section() {
            var app = createTemporaryObject(fakeMaker, root, { status: JSON.stringify({ song: null }) })
            var start = createTemporaryObject(startMaker, root, { app: app, width: root.width, height: root.height })
            app.playlists = JSON.stringify(lists())
            app.end("playlists", "failed", "no answer")
            compare(findChild(start, "playlist"), null)
        }

        function test_a_tap_names_the_playlist() {
            var app = createTemporaryObject(fakeMaker, root, { status: JSON.stringify({ song: null }) })
            var start = createTemporaryObject(startMaker, root, { app: app, width: root.width, height: root.height })
            var got = []
            start.playlistPicked.connect(function (id) { got.push(id) })
            app.playlists = JSON.stringify(lists())
            app.end("playlists", "ok")
            var r = findChild(start, "playlist")
            // The layout sets the rows below each other a moment later.
            wait(50)
            mouseClick(r, 80, 10)
            compare(got, ["p1"])
        }

        function test_the_page_asks_for_its_playlist_and_shows_it() {
            var t = opened()
            compare(t.app.calls[0].kind, "playlist")
            compare(t.app.calls[0].args[0], "p1")
            compare(findChild(t.view, "name").text, "Night drives")
            compare(findChild(t.view, "comment").text, "For the road")
            compare(findChild(t.view, "songs").count, 3)
        }

        function test_a_tap_on_a_row_plays_from_there() {
            var t = opened()
            var played = 0
            t.view.played.connect(function () { played++ })
            var list = findChild(t.view, "songs")
            tryVerify(function () { return list.itemAtIndex(1) !== null })
            // Left of the buttons at the row's end.
            mouseClick(list.itemAtIndex(1), 10, 10)
            compare(last(t.app), 'playFrom ["a","b","c"] 1 next')
            compare(played, 1)
        }

        function test_play_all_starts_at_the_first_song() {
            var t = opened()
            mouseClick(findChild(t.view, "playAll"))
            compare(last(t.app), 'playFrom ["a","b","c"] 0 next')
        }

        function test_an_empty_playlist_has_no_play_button() {
            var app = createTemporaryObject(fakeMaker, root, { status: JSON.stringify({ song: null }) })
            var view = createTemporaryObject(viewMaker, root, { app: app, playlistId: "p1", width: root.width, height: root.height })
            app.end("playlist", "empty")
            verify(!findChild(view, "playAll").visible)
        }

        function test_a_tap_on_the_start_opens_the_page() {
            var app = createTemporaryObject(fakeMaker, root, { status: JSON.stringify({ song: null }) })
            var pages = createTemporaryObject(pagesMaker, root, { app: app, first: blank, width: root.width, height: root.height })
            verify(pages, pagesMaker.errorString())
            pages.openPlaylist("p2")
            tryCompare(pages, "depth", 2)
            compare(app.calls[app.calls.length - 1].kind, "playlist")
            compare(app.calls[app.calls.length - 1].args[0], "p2")
        }
    }
}
