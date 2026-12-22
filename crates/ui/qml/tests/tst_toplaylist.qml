import QtQuick
import QtTest

// "Add to playlist": the menu offers the playlists that can be written, a choice sends the
// songs, "new" asks for a name first.
Item {
    id: root
    width: 400
    height: 400

    TestCase {
        name: "ToPlaylist"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component buttonMaker: Qt.createComponent(Qt.resolvedUrl("../PlaylistButton.qml"))

        function lists() {
            return [
                { id: "p1", name: "Night drives", owner: "ada", readonly: false },
                { id: "p2", name: "Most played", owner: "ada", readonly: true },
                { id: "p3", name: "Not mine", owner: "bob", readonly: false },
                { id: "p4", name: "Mornings", owner: "ada", readonly: false }
            ]
        }
        function made() {
            var app = createTemporaryObject(fakeMaker, root, { settings: JSON.stringify({ navidrome: { user: "ada" } }) })
            var button = createTemporaryObject(buttonMaker, root, { app: app, songs: [{ id: "s1" }, { id: "s2" }] })
            verify(button, buttonMaker.errorString())
            return { app: app, button: button, menu: findChild(button, "playlistMenu") }
        }
        function opened() {
            var m = made()
            m.button.clicked()
            m.app.playlists = JSON.stringify(lists())
            m.app.end("playlists", "ok")
            return m
        }
        // The menu's entries of one kind, in order: its skin is an item of the menu too.
        function entries(menu, name) {
            var found = []
            for (var i = 0; i < menu.count; i++) {
                if (menu.itemAt(i).objectName === name) {
                    found.push(menu.itemAt(i))
                }
            }
            return found
        }
        function last(app) {
            var call = app.calls[app.calls.length - 1]
            return call ? call.kind + " " + call.args.join(" ") : ""
        }

        function test_the_menu_lists_only_playlists_that_can_be_written() {
            var m = opened()
            compare(m.app.count("playlists"), 1)
            var items = entries(m.menu, "playlistItem")
            compare(items.length, 2)
            compare(items[0].text, "Night drives")
            compare(items[1].text, "Mornings")
            compare(entries(m.menu, "playlistNew").length, 1)
        }

        function test_a_playlist_that_failed_to_load_leaves_only_new() {
            var m = made()
            m.button.clicked()
            m.app.end("playlists", "failed", "no answer")
            compare(entries(m.menu, "playlistItem").length, 0)
            compare(entries(m.menu, "playlistNew").length, 1)
        }

        function test_a_second_open_that_brings_nothing_shows_no_old_playlists() {
            var m = opened()
            compare(entries(m.menu, "playlistItem").length, 2)
            m.button.clicked()
            m.app.playlists = "[]"
            m.app.end("playlists", "empty")
            compare(entries(m.menu, "playlistItem").length, 0)

            m.button.clicked()
            m.app.end("playlists", "failed", "no answer")
            compare(entries(m.menu, "playlistItem").length, 0)
        }

        function test_a_choice_sends_the_songs() {
            var m = opened()
            entries(m.menu, "playlistItem")[1].triggered()
            compare(last(m.app), 'addToPlaylist p4 ["s1","s2"]')
        }

        function test_a_tick_shows_once_the_server_took_it() {
            var m = opened()
            entries(m.menu, "playlistItem")[0].triggered()
            compare(m.button.icon.name, "list-add")
            m.app.end("toPlaylist", "ok")
            compare(m.button.icon.name, "checkmark")
        }

        function test_no_tick_when_it_failed() {
            var m = opened()
            entries(m.menu, "playlistItem")[0].triggered()
            m.app.end("toPlaylist", "failed", "read only")
            compare(m.button.icon.name, "list-add")
        }

        function test_new_asks_for_a_name_then_sends_it() {
            var m = opened()
            var dialog = findChild(m.button, "playlistNaming")
            entries(m.menu, "playlistNew")[0].triggered()
            tryCompare(dialog, "visible", true)
            var field = findChild(m.button, "playlistName")
            compare(dialog.acceptEnabled, false)
            field.text = "  Road  "
            compare(dialog.acceptEnabled, true)
            dialog.accept()
            compare(last(m.app), 'newPlaylist Road ["s1","s2"]')
        }
    }
}
