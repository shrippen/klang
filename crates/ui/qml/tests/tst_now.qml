import QtQuick
import QtTest
import "probe.js" as Probe

// The everyday player against the fake app: what it shows of status and queue, and what its
// controls ask of the player.
Item {
    id: root
    width: 460
    height: 1400

    TestCase {
        name: "NowPage"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../NowPage.qml"))

        function song(id) {
            return { id: id, title: "Title " + id, artist: "Artist " + id, album: "Album", duration: 100, cover: "al-" + id }
        }

        // The queue of these ids, keys 1, 2, …; `playing` is a key or null.
        function queueOf(ids, playing, waits) {
            var entries = ids.map(function (id, i) { return { key: i + 1, broken: false, song: song(id) } })
            return JSON.stringify({ playing: playing, waits: waits === undefined ? null : waits, entries: entries })
        }

        function playing(id, position, paused) {
            return JSON.stringify({ song: song(id), next: null, position: position, length: 100, paused: paused === true })
        }

        function open(props) {
            var app = createTemporaryObject(fakeMaker, root, props || {})
            verify(app, fakeMaker.errorString())
            var page = createTemporaryObject(maker, root, { app: app, width: root.width, height: root.height })
            verify(page, maker.errorString())
            waitForRendering(page)
            return { app: app, page: page }
        }

        function find(page, name) {
            var item = findChild(page, name)
            verify(item, name)
            return item
        }

        function titles(page) {
            var model = find(page, "coming").model
            var out = []
            for (var i = 0; i < model.count; i++) {
                out.push(model.get(i).title.substring(6))
            }
            return out.join(" ")
        }

        function last(app) {
            var call = app.calls[app.calls.length - 1]
            return call.kind + " " + call.args.join(",")
        }

        function test_what_comes_is_listed_without_the_song_playing() {
            var t = open({ status: playing("b", 10), queue: queueOf(["a", "b", "c", "d"], 2) })
            compare(titles(t.page), "c d")
            compare(t.page.song.id, "b")
            compare(find(t.page, "position").text, "0:10")
            // 90 s of b and 200 s to come.
            compare(t.page.comingSeconds, 200)
            verify(find(t.page, "comingText").text.indexOf("2 Songs") >= 0
                || find(t.page, "comingText").text.indexOf("2 songs") >= 0)
        }

        // After a restart: nothing sounds, the song and its second are there, play goes on.
        function test_a_waiting_queue_shows_its_song_and_goes_on() {
            var t = open({ status: JSON.stringify({ song: null }), queue: queueOf(["a", "b", "c"], 2, 63) })
            compare(t.page.song.id, "b")
            compare(find(t.page, "position").text, "1:03")
            verify(!find(t.page, "seek").enabled)
            mouseClick(find(t.page, "play"))
            compare(last(t.app), "resume ")
        }

        function test_the_buttons() {
            var t = open({ status: playing("a", 5), queue: queueOf(["a", "b"], 1) })
            mouseClick(find(t.page, "play"))
            compare(last(t.app), "pause ")
            t.app.status = playing("a", 5, true)
            mouseClick(find(t.page, "play"))
            compare(last(t.app), "resume ")
            mouseClick(find(t.page, "skip"))
            compare(last(t.app), "skip ")
            mouseClick(find(t.page, "back"))
            compare(last(t.app), "back ")
            mouseClick(find(t.page, "clear"))
            compare(last(t.app), "queueClear ")
        }

        // The song's position must not pull the handle from under the hand.
        function test_seeking_asks_once_on_release() {
            var t = open({ status: playing("a", 5), queue: queueOf(["a"], 1) })
            var seek = find(t.page, "seek")
            mousePress(seek, seek.width / 2, seek.height / 2)
            mouseMove(seek, seek.width * 0.75, seek.height / 2)
            t.app.status = playing("a", 6)
            verify(seek.value > 50, "pulled back to " + seek.value)
            compare(t.app.count("seek"), 0)
            mouseRelease(seek, seek.width * 0.75, seek.height / 2)
            compare(t.app.count("seek"), 1)
            // The status from before the answer does not throw it back.
            t.app.status = playing("a", 7)
            verify(seek.value > 50, "thrown back to " + seek.value)
            t.app.status = playing("a", 80)
            tryCompare(seek, "value", 80)
        }

        function test_a_row_jumps_and_its_button_removes() {
            var t = open({ status: playing("a", 5), queue: queueOf(["a", "b", "c"], 1) })
            var slot = find(t.page, "coming").itemAtIndex(1)
            mouseClick(find(slot, "song"))
            compare(last(t.app), "jump 3")
            var calls = t.app.calls.length
            mouseClick(find(slot, "remove"))
            compare(last(t.app), "queueRemove 3")
            compare(t.app.calls.length, calls + 1, "removing also jumped")
        }

        // Space on the handle, then the arrow keys.
        function test_a_row_is_moved_by_keys() {
            var t = open({ status: playing("a", 5), queue: queueOf(["a", "b", "c", "d"], 1) })
            var handle = find(find(t.page, "coming").itemAtIndex(0), "handle")
            handle.forceActiveFocus()
            keyClick(Qt.Key_Space)
            keyClick(Qt.Key_Down)
            compare(titles(t.page), "c b d")
            compare(last(t.app), "queueMove 2,4")
            keyClick(Qt.Key_Down)
            compare(titles(t.page), "c d b")
            compare(last(t.app), "queueMove 2,-1")
        }

        // While a row is dragged the queue's older answers do not move the rows back.
        function test_a_drag_is_not_disturbed_by_the_queue() {
            var t = open({ status: playing("a", 5), queue: queueOf(["a", "b", "c", "d"], 1) })
            var list = find(t.page, "coming")
            var handle = find(list.itemAtIndex(0), "handle")
            var step = list.itemAtIndex(0).height
            mousePress(handle)
            for (var y = 0; y <= step * 1.5; y += 4) {
                mouseMove(handle, handle.width / 2, handle.height / 2 + y)
            }
            verify(t.page.dragging)
            verify(t.app.count("queueMove") > 0, "nothing moved")
            var moved = titles(t.page)
            t.app.queue = queueOf(["a", "b", "c", "d"], 1, null)
            compare(titles(t.page), moved)
            mouseRelease(handle)
            verify(!t.page.dragging)
            // Nor the one from before the answer, right after letting go.
            compare(titles(t.page), moved)
            // What the player says in the end counts.
            tryVerify(function () { return titles(t.page) === "b c d" })
        }

        // A new song takes its row away and leaves the list where it was scrolled to.
        function test_the_next_song_keeps_the_place_in_the_list() {
            var ids = []
            for (var i = 0; i < 60; i++) {
                ids.push("s" + i)
            }
            var t = open({ status: playing("s0", 5), queue: queueOf(ids, 1) })
            var list = find(t.page, "coming")
            list.positionViewAtIndex(40, ListView.Beginning)
            var before = list.contentY
            t.app.queue = queueOf(ids, 2)
            compare(list.count, 58)
            verify(Math.abs(list.contentY - before) < 200, before + " became " + list.contentY)
        }

        // Put on from an empty page: the cover comes in above the albums and is seen.
        function test_the_first_song_is_shown_from_the_top() {
            var t = open({ status: JSON.stringify({ song: null }) })
            t.app.queue = queueOf(["a", "b"], 1)
            t.app.status = playing("a", 1)
            waitForRendering(t.page)
            wait(50)
            var list = find(t.page, "coming")
            var cover = find(t.page, "cover")
            verify(cover.mapToItem(list, 0, 0).y >= 0, "cover at " + cover.mapToItem(list, 0, 0).y)
        }

        function test_the_arrow_keys_seek_by_seconds() {
            var t = open({ status: playing("a", 50), queue: queueOf(["a"], 1) })
            find(t.page, "seek").forceActiveFocus()
            keyClick(Qt.Key_Right)
            compare(last(t.app), "seek 55")
        }

        // Plasma's slider takes the wheel: scrolling past it must not move the song.
        function test_the_wheel_does_not_seek() {
            var t = open({ status: playing("a", 50), queue: queueOf(["a"], 1) })
            var seek = find(t.page, "seek")
            var list = find(t.page, "coming")
            t.page.height = 500
            waitForRendering(t.page)
            var before = list.contentY
            mouseWheel(seek, seek.width / 2, seek.height / 2, 0, -120)
            compare(t.app.count("seek"), 0)
            tryVerify(function () { return list.contentY > before }, 1000, "the page did not scroll")
        }

        function test_albums_that_do_not_load_say_why() {
            var t = open({ status: JSON.stringify({ song: null }) })
            t.app.end("shelf", "failed", "server gone")
            verify(Probe.states(t.page).some(function (s) { return s.text.indexOf("server gone") >= 0 }))
            mouseClick(find(t.page, "others"))
            t.app.end("shelf", "empty")
            verify(Probe.states(t.page).some(function (s) { return /Keine Alben|No albums/.test(s.title) }))
        }

        function test_a_closed_message_does_not_hide_the_next() {
            var t = open({ trouble: "one" })
            var message = find(t.page, "trouble")
            verify(message.visible)
            // What its close button does.
            message.visible = false
            t.app.trouble = "two"
            verify(message.visible)
            t.app.trouble = ""
            verify(!message.visible)
        }

        function test_a_closed_message_comes_back_with_the_same_words() {
            var t = open({ trouble: "one" })
            var message = find(t.page, "trouble")
            // A page hidden and shown again keeps it: nobody closed it.
            t.page.visible = false
            t.page.visible = true
            compare(t.app.trouble, "one")
            verify(message.visible)
            message.visible = false
            t.app.trouble = "one"
            verify(message.visible)
        }

        // Back from a mode: the player ends its scene, whether its voices sing or still load.
        function test_opening_goes_back_to_the_queue() {
            var t = open({ status: JSON.stringify({ song: null }) })
            compare(last(t.app), "toQueue 1.5")
            compare(t.app.count("toQueue"), 1)
        }

        // While they glide out the page shows the queue's song, and can pause.
        function test_under_a_mode_s_voices_the_queue_is_shown() {
            var t = open({ status: playing("x", 5), queue: queueOf(["a", "b"], 1, 63) })
            compare(t.page.song.id, "a")
            compare(t.page.position, 63)
            t.page.toggle()
            compare(last(t.app), "pause ")
        }

        function test_the_cover_comes_by_signal_and_only_its_own() {
            var t = open({ status: playing("a", 5), queue: queueOf(["a"], 1) })
            var asked = t.app.calls.filter(function (c) { return c.kind === "cover" })
            compare(asked.length, 1)
            compare(asked[0].args[0], "al-a")
            var cover = find(t.page, "cover")
            t.app.coverReady("al-b", asked[0].args[1], "file:///b")
            compare(cover.url, "")
            t.app.coverReady("al-a", asked[0].args[1], "file:///a")
            compare(cover.url, "file:///a")
        }

        function test_an_album_is_put_on_from_its_first_song() {
            var t = open({ status: JSON.stringify({ song: null }) })
            compare(t.page.song, null)
            t.app.shelf = JSON.stringify([{ id: "x", name: "X", artist: "Y", cover: null, songs: [song("a"), song("b")] }])
            t.app.end("shelf", "ok")
            mouseClick(find(t.page, "album"))
            compare(last(t.app), 'playFrom ["a","b"],0,next')
        }
    }
}
