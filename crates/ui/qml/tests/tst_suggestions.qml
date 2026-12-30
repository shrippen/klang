import QtQuick
import QtTest

// A playlist's two extras: playing it smoothed, and the suggestions under it.
Item {
    id: root
    width: 700
    height: 900

    TestCase {
        name: "PlaylistExtras"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component viewMaker: Qt.createComponent(Qt.resolvedUrl("../PlaylistView.qml"))

        function song(id) {
            return { id: id, title: "Song " + id, artist: "Ada", duration: 100, cover: null }
        }
        function playlist(ids, readonly) {
            return JSON.stringify({ id: "p1", name: "Night drives", comment: "", count: ids.length,
                duration: 100 * ids.length, cover: null, readonly: !!readonly, songs: ids.map(song) })
        }
        function opened(extra, readonly) {
            var app = createTemporaryObject(fakeMaker, root, Object.assign({ status: JSON.stringify({ song: null }) }, extra || {}))
            var view = createTemporaryObject(viewMaker, root, { app: app, playlistId: "p1", width: root.width, height: root.height })
            verify(view, viewMaker.errorString())
            app.playlist = playlist(["a", "b"], readonly)
            app.end("playlist", "ok")
            return { app: app, view: view }
        }
        function suggest(t, ids) {
            t.app.suggestions = JSON.stringify({ id: "p1", songs: ids.map(song) })
            t.app.end("suggestions", ids.length ? "ok" : "empty")
            wait(50)
        }
        function footer(t) {
            return findChild(t.view, "songs").footerItem
        }
        function titles(t) {
            var found = []
            var all = footer(t).children
            for (var i = 0; i < all.length; i++) {
                if (all[i].objectName === "suggestion") {
                    found.push(all[i].text)
                }
            }
            return found
        }
        function row(t, index) {
            var all = footer(t).children
            var found = []
            for (var i = 0; i < all.length; i++) {
                if (all[i].objectName === "suggestion") {
                    found.push(all[i])
                }
            }
            return found[index]
        }
        function last(app) {
            var call = app.calls[app.calls.length - 1]
            return call.kind + " " + call.args.join(" ")
        }

        function test_smooth_order_plays_and_shows_the_player_once_it_does() {
            var t = opened({}, true)
            var played = 0
            t.view.played.connect(function () { played++ })
            var button = findChild(t.view, "smooth")
            verify(button.enabled)
            verify(!findChild(t.view, "smoothNeeds").visible)
            button.clicked()
            compare(last(t.app), "smooth p1")
            verify(!button.enabled)
            compare(played, 0)
            t.app.end("smooth", "ok")
            compare(played, 1)
            verify(button.enabled)
        }

        function test_other_music_chosen_meanwhile_keeps_the_page() {
            var t = opened()
            var played = 0
            t.view.played.connect(function () { played++ })
            findChild(t.view, "smooth").clicked()
            t.app.end("smooth", "replaced")
            compare(played, 0)
            verify(findChild(t.view, "smooth").enabled)
        }

        function test_without_audiomuse_both_say_why() {
            var t = opened({ muse: false })
            verify(!findChild(t.view, "smooth").enabled)
            verify(findChild(t.view, "smoothNeeds").visible)
            suggest(t, [])
            compare(titles(t), [])
            var told = false
            function seek(item) {
                if (item.title === "AudioMuse-AI is missing" || item.title === "AudioMuse-AI fehlt") {
                    told = true
                }
                for (var i = 0; i < item.children.length; i++) {
                    seek(item.children[i])
                }
            }
            seek(footer(t))
            verify(told)
        }

        function test_a_read_only_playlist_gets_no_suggestions() {
            var t = opened({}, true)
            compare(t.app.count("suggestions"), 0)
            verify(!footer(t).visible)
        }

        function test_six_are_shown_and_the_next_moves_up() {
            var t = opened()
            compare(t.app.count("suggestions"), 1)
            suggest(t, ["1", "2", "3", "4", "5", "6", "7"])
            compare(titles(t).length, 6)
            // As by a click or the keyboard: the button has the focus.
            row(t, 0).addButton.forceActiveFocus()
            row(t, 0).addButton.clicked()
            compare(last(t.app), 'addToPlaylist p1 ["1"]')
            verify(!row(t, 1).addButton.enabled)

            t.app.end("toPlaylist", "ok")
            t.app.playlist = playlist(["a", "b", "1"])
            t.app.end("playlist", "ok")
            wait(50)
            compare(titles(t), ["Song 2", "Song 3", "Song 4", "Song 5", "Song 6", "Song 7"])
            tryVerify(function () { return row(t, 0).addButton.activeFocus })
            compare(t.app.count("suggestions"), 1)
        }

        function test_new_ones_are_asked_for_only_when_all_are_used() {
            var t = opened()
            suggest(t, ["1"])
            t.app.playlist = playlist(["a", "b", "1"])
            t.view.reload()
            t.app.end("playlist", "ok")
            compare(t.app.count("suggestions"), 2)
            suggest(t, [])
            t.view.reload()
            t.app.end("playlist", "ok")
            compare(t.app.count("suggestions"), 2)
        }

        function test_an_answer_for_another_playlist_is_not_shown() {
            var t = opened()
            t.app.suggestions = JSON.stringify({ id: "p9", songs: [song("1")] })
            t.app.end("suggestions", "ok")
            wait(50)
            compare(titles(t), [])
        }

        function test_on_a_narrow_window_everything_stays_inside() {
            var t = opened()
            t.view.width = 360
            suggest(t, ["1"])
            var names = ["smooth", "playAll", "addAll", "playlistAll"]
            names.forEach(function (name) {
                var button = findChild(t.view, name)
                var right = button.mapToItem(t.view, button.width, 0).x
                verify(right <= 360, name + " ends at " + right)
            })
            var add = row(t, 0).addButton
            verify(add.mapToItem(t.view, add.width, 0).x <= 360)
        }

        function test_a_song_whose_id_is_part_of_another_is_still_suggested() {
            var t = opened()
            t.app.playlist = playlist(["a", "12"])
            t.view.reload()
            t.app.end("playlist", "ok")
            suggest(t, ["1", "2", "12"])
            compare(titles(t), ["Song 1", "Song 2"])
        }

        function test_focus_taken_elsewhere_stays_there() {
            var t = opened()
            suggest(t, ["1", "2"])
            row(t, 0).addButton.clicked()
            var other = findChild(t.view, "playAll")
            other.forceActiveFocus()
            t.app.end("toPlaylist", "ok")
            t.app.playlist = playlist(["a", "b", "1"])
            t.app.end("playlist", "ok")
            wait(50)
            verify(other.activeFocus)
        }

        // Else the space bar would add a song the person never chose.
        function test_focus_on_another_control_of_the_suggestions_stays_there() {
            var t = opened()
            suggest(t, ["1", "2", "3"])
            row(t, 0).addButton.forceActiveFocus()
            row(t, 0).addButton.clicked()
            findChild(row(t, 2), "heart").forceActiveFocus()
            t.app.end("toPlaylist", "ok")
            t.app.playlist = playlist(["a", "b", "1"])
            t.app.end("playlist", "ok")
            wait(50)
            compare(row(t, 1).text, "Song 3")
            verify(findChild(row(t, 1), "heart").activeFocus)
        }

        function test_a_hidden_page_takes_no_focus() {
            var t = opened()
            suggest(t, ["1", "2"])
            row(t, 0).addButton.clicked()
            t.app.end("toPlaylist", "ok")
            t.view.visible = false
            t.app.playlist = playlist(["a", "b", "1"])
            t.app.end("playlist", "ok")
            wait(50)
            verify(!row(t, 0).addButton.activeFocus)
        }

        function test_after_a_failure_the_next_occasion_asks_again_data() {
            return [
                { tag: "shown again", act: function (t) { t.view.visible = false; t.view.visible = true } },
                { tag: "reloaded", act: function (t) { t.view.reload(); t.app.end("playlist", "ok") } },
                { tag: "audiomuse", act: function (t) { t.app.muse = false; t.app.muse = true } },
                { tag: "connected", act: function (t) { t.app.ready = false; t.app.ready = true } }
            ]
        }
        function test_after_a_failure_the_next_occasion_asks_again(data) {
            var t = opened()
            t.app.end("suggestions", "failed", "no answer")
            wait(50)
            compare(t.app.count("suggestions"), 1)
            data.act(t)
            wait(50)
            compare(t.app.count("suggestions"), 2)
        }

        function test_an_answer_without_audiomuse_is_asked_again_once_it_is_there() {
            var t = opened({ muse: false })
            suggest(t, [])
            t.app.muse = true
            compare(t.app.count("suggestions"), 2)
        }

        function test_a_tap_on_a_suggestion_plays_them() {
            var t = opened()
            suggest(t, ["1", "2"])
            row(t, 1).clicked()
            compare(last(t.app), 'playFrom ["1","2"] 1 next welcome')
        }

        // The setting for songs of a list holds here too.
        function test_a_tap_plays_only_that_song_if_set() {
            var t = opened()
            t.app.settings = '{"tap-plays-one":true}'
            suggest(t, ["1", "2"])
            row(t, 1).clicked()
            compare(last(t.app), 'playFrom ["2"] 0 next welcome')
        }
    }
}
