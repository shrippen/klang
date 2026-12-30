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
            compare(last(t.app), 'playFrom ["a","b","c"] 1 next welcome')
            compare(played, 1)
        }

        function test_play_all_starts_at_the_first_song() {
            var t = opened()
            mouseClick(findChild(t.view, "playAll"))
            compare(last(t.app), 'playFrom ["a","b","c"] 0 next welcome')
        }

        function test_an_empty_playlist_has_no_play_button() {
            var app = createTemporaryObject(fakeMaker, root, { status: JSON.stringify({ song: null }) })
            var view = createTemporaryObject(viewMaker, root, { app: app, playlistId: "p1", width: root.width, height: root.height })
            app.end("playlist", "empty")
            verify(!findChild(view, "playAll").visible)
        }

        // The row's menu entry `name`: the menu is opened through its button.
        function rowEntry(t, index, name) {
            var list = findChild(t.view, "songs")
            tryVerify(function () { return list.itemAtIndex(index) !== null })
            var button = findChild(list.itemAtIndex(index), "songMenuButton")
            button.clicked()
            var menu = findChild(list.itemAtIndex(index), "songMenu")
            for (var i = 0; i < menu.count; i++) {
                if (menu.itemAt(i).objectName === name) {
                    return menu.itemAt(i)
                }
            }
            return null
        }

        function test_rename_asks_a_name_and_sends_it() {
            var t = opened()
            findChild(t.view, "rename").clicked()
            var naming = findChild(t.view, "playlistNaming")
            tryCompare(naming, "visible", true)
            var field = findChild(naming, "playlistName")
            compare(field.text, "Night drives")
            field.text = "  Mornings "
            naming.accept()
            compare(last(t.app), 'renamePlaylist p1 Mornings')
            // Done: the page asks for the list again.
            t.app.end("toPlaylist", "ok")
            compare(t.app.count("playlist"), 2)
        }

        function test_delete_asks_first_then_deletes_and_goes_back() {
            var t = opened()
            var went = 0
            t.view.back.connect(function () { went++ })
            findChild(t.view, "delete").clicked()
            var dialog = findChild(t.view, "deleteDialog")
            tryCompare(dialog, "visible", true)
            compare(t.app.count("deletePlaylist"), 0)

            dialog.accept()
            compare(last(t.app), "deletePlaylist p1")
            compare(went, 0)
            t.app.end("toPlaylist", "ok")
            compare(went, 1)
        }

        function test_keeping_the_playlist_sends_nothing() {
            var t = opened()
            findChild(t.view, "delete").clicked()
            var dialog = findChild(t.view, "deleteDialog")
            tryCompare(dialog, "visible", true)
            dialog.reject()
            compare(t.app.count("deletePlaylist"), 0)
        }

        function test_a_failed_delete_stays() {
            var t = opened()
            var went = 0
            t.view.back.connect(function () { went++ })
            findChild(t.view, "delete").clicked()
            findChild(t.view, "deleteDialog").accept()
            t.app.end("toPlaylist", "failed", "no")
            compare(went, 0)
        }

        function test_a_song_is_removed_by_its_place() {
            var t = opened()
            rowEntry(t, 1, "removeSong").triggered()
            compare(last(t.app), "removeFromPlaylist p1 1 b")
            t.app.end("toPlaylist", "ok")
            compare(t.app.count("playlist"), 2)
        }

        function test_a_song_moves_a_step_and_the_ends_cannot_leave() {
            var t = opened()
            rowEntry(t, 1, "moveUp").triggered()
            compare(last(t.app), "movePlaylistSong p1 1 0 b")
            t.app.end("toPlaylist", "ok")
            rowEntry(t, 1, "moveDown").triggered()
            compare(last(t.app), "movePlaylistSong p1 1 2 b")
            t.app.end("toPlaylist", "ok")
            verify(!rowEntry(t, 0, "moveUp").enabled)
            verify(!rowEntry(t, 2, "moveDown").enabled)
        }

        function test_the_focus_goes_with_a_moved_song_data() {
            return [
                { tag: "down", from: 1, entry: "moveDown", to: 2, order: ["a", "c", "b"] },
                { tag: "up", from: 2, entry: "moveUp", to: 1, order: ["a", "c", "b"] }
            ]
        }
        function test_the_focus_goes_with_a_moved_song(data) {
            var t = opened()
            var entry = rowEntry(t, data.from, data.entry)
            var list = findChild(t.view, "songs")
            findChild(list.itemAtIndex(data.from), "songMenuButton").forceActiveFocus()
            entry.triggered()
            t.app.end("toPlaylist", "ok")
            var moved = lists()[0]
            moved.songs = data.order.map(song)
            t.app.playlist = JSON.stringify(moved)
            t.app.end("playlist", "ok")
            tryVerify(function () {
                var row = list.itemAtIndex(data.to)
                return row !== null && row.activeFocus
            })
        }

        function test_edits_are_off_while_a_write_waits() {
            var t = opened()
            verify(rowEntry(t, 1, "removeSong").enabled)
            verify(findChild(t.view, "rename").enabled)
            rowEntry(t, 1, "removeSong").triggered()

            verify(!rowEntry(t, 0, "removeSong").enabled)
            verify(!rowEntry(t, 1, "moveDown").enabled)
            verify(!rowEntry(t, 1, "moveUp").enabled)
            verify(!findChild(t.view, "rename").enabled)
            verify(!findChild(t.view, "delete").enabled)

            // The write is done, but the list shown is the old one until the reload ends.
            t.app.end("toPlaylist", "ok")
            verify(!rowEntry(t, 0, "removeSong").enabled)
            verify(!findChild(t.view, "delete").enabled)

            t.app.end("playlist", "ok")
            verify(rowEntry(t, 0, "removeSong").enabled)
            verify(findChild(t.view, "delete").enabled)
        }

        function test_a_refused_edit_reloads_the_list_and_frees_the_menus() {
            var t = opened()
            rowEntry(t, 1, "removeSong").triggered()
            var loads = t.app.count("playlist")
            t.app.end("toPlaylist", "failed", "the playlist changed; reloaded")
            compare(t.app.count("playlist"), loads + 1)
            t.app.end("playlist", "ok")
            verify(rowEntry(t, 1, "removeSong").enabled)
        }

        function test_someone_elses_playlist_shows_no_editing() {
            var app = createTemporaryObject(fakeMaker, root, { status: JSON.stringify({ song: null }), settings: JSON.stringify({ navidrome: { user: "ada" } }) })
            var view = createTemporaryObject(viewMaker, root, { app: app, playlistId: "p1", width: root.width, height: root.height })
            var theirs = lists()[0]
            theirs.owner = "bob"
            theirs.songs = [song("a")]
            app.playlist = JSON.stringify(theirs)
            app.end("playlist", "ok")
            verify(!findChild(view, "rename").visible)
            verify(!findChild(view, "delete").visible)
            var list = findChild(view, "songs")
            tryVerify(function () { return list.itemAtIndex(0) !== null })
            verify(!findChild(list.itemAtIndex(0), "songMenuButton").visible)

            theirs.owner = "ada"
            app.playlist = JSON.stringify(theirs)
            app.end("playlist", "ok")
            verify(findChild(view, "rename").visible)
        }

        function test_a_read_only_playlist_cannot_be_edited() {
            var app = createTemporaryObject(fakeMaker, root, { status: JSON.stringify({ song: null }) })
            var view = createTemporaryObject(viewMaker, root, { app: app, playlistId: "p2", width: root.width, height: root.height })
            var smart = lists()[1]
            smart.songs = [song("a")]
            app.playlist = JSON.stringify(smart)
            app.end("playlist", "ok")
            verify(!findChild(view, "rename").visible)
            verify(!findChild(view, "delete").visible)
            var list = findChild(view, "songs")
            tryVerify(function () { return list.itemAtIndex(0) !== null })
            verify(!findChild(list.itemAtIndex(0), "songMenuButton").visible)
        }

        function test_an_emptied_playlist_can_still_be_deleted() {
            var t = opened()
            var emptied = lists()[0]
            emptied.songs = []
            t.app.playlist = JSON.stringify(emptied)
            t.app.end("playlist", "empty")
            verify(findChild(t.view, "delete").visible)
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
