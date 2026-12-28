import QtQuick
import QtTest
import "../lang.js" as Lang

// "Davor" in the tab "Jetzt": what stands before the song playing, newest on top.
Item {
    id: root
    width: 460
    height: 1400

    TestCase {
        name: "NowPast"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../NowTab.qml"))

        function t_(de, en) { return Lang.t(de, en) }
        function song(id) {
            return { id: id, title: "Title " + id, artist: "Artist " + id, album: "Album", duration: 100, cover: null }
        }
        // Keys are places, 1, 2, …, from `first` on.
        function queueOf(ids, playing, waits, first) {
            var from = first || 1
            var entries = ids.map(function (id, i) { return { key: from + i, broken: false, song: song(id) } })
            return JSON.stringify({ playing: playing, waits: waits === undefined ? null : waits, entries: entries })
        }
        function on(id) {
            return JSON.stringify({ song: song(id), position: 10, length: 100, paused: false })
        }
        function many(n) {
            var ids = []
            for (var i = 0; i < n; i++) {
                ids.push("s" + i)
            }
            return ids
        }

        function open(props, width, height) {
            var app = createTemporaryObject(fakeMaker, root, props || {})
            verify(app, fakeMaker.errorString())
            var page = createTemporaryObject(maker, root, { app: app, width: width || root.width,
                                                            height: height || root.height })
            verify(page, maker.errorString())
            waitForRendering(page)
            return { app: app, page: page }
        }
        function find(item, name) {
            var found = findChild(item, name)
            verify(found, name)
            return found
        }
        function list(t) { return find(t.page, "coming") }
        function sides(t) { return find(t.page, "sides") }
        function toPast(t) {
            mouseClick(sides(t).tabAt(1))
            compare(sides(t).currentIndex, 1)
            list(t).forceLayout()
            waitForRendering(t.page)
        }
        // Where the switch is out of sight.
        function choosePast(t) {
            sides(t).select(1)
            compare(sides(t).currentIndex, 1)
            list(t).forceLayout()
            waitForRendering(t.page)
        }
        function titles(t) {
            var model = list(t).model
            var out = []
            for (var i = 0; i < model.count; i++) {
                out.push(model.get(i).title.substring(6))
            }
            return out.join(" ")
        }
        function rowAt(t, i) {
            list(t).forceLayout()
            var slot = list(t).itemAtIndex(i)
            verify(slot, "no row " + i)
            return slot
        }
        function last(app) {
            var call = app.calls[app.calls.length - 1]
            return call.kind + " " + call.args.join(",")
        }

        function test_without_anything_before_there_is_no_switch() {
            var t = open({ status: on("a"), queue: queueOf(["a", "b"], 1) })
            verify(!sides(t).visible)
            verify(find(t.page, "queueLabel").visible)
        }

        function test_it_opens_on_what_comes_and_lists_what_was_newest_first() {
            var t = open({ status: on("d"), queue: queueOf(["a", "b", "c", "d", "e"], 4) })
            verify(sides(t).visible)
            verify(!find(t.page, "queueLabel").visible)
            compare(sides(t).currentIndex, 0)
            compare(titles(t), "e")
            toPast(t)
            compare(titles(t), "c b a")
            compare(find(t.page, "comingText").text, t_("3 Songs", "3 songs"))
            verify(!find(t.page, "saveQueue").visible)
            verify(!find(t.page, "clear").visible)
            var slot = rowAt(t, 0)
            verify(!find(slot, "handle").visible)
            verify(!find(slot, "remove").visible)
            mouseClick(sides(t).tabAt(0))
            compare(titles(t), "e")
            verify(find(t.page, "clear").visible)
            verify(find(rowAt(t, 0), "handle").visible)
            verify(!find(rowAt(t, 0), "again").visible)
        }

        // A song standing twice: each row has its own entry.
        function test_a_tap_and_the_button_take_the_right_entry() {
            var t = open({ status: on("c"), queue: queueOf(["a", "b", "a", "c"], 4) })
            toPast(t)
            mouseClick(find(rowAt(t, 0), "song"))
            compare(last(t.app), "jump 3")
            mouseClick(find(rowAt(t, 2), "song"))
            compare(last(t.app), "jump 1")
            var calls = t.app.calls.length
            mouseClick(find(rowAt(t, 1), "again"))
            compare(last(t.app), 'queueAdd ["b"],next')
            compare(t.app.calls.length, calls + 1, "the button also jumped")
        }

        function test_the_next_song_adds_a_row_on_top_and_leaves_the_keys() {
            var t = open({ status: on("c"), queue: queueOf(["a", "b", "c", "d"], 3) })
            toPast(t)
            var row = find(rowAt(t, 1), "song")
            row.forceActiveFocus(Qt.TabFocusReason)
            t.app.queue = queueOf(["a", "b", "c", "d"], 4)
            compare(titles(t), "c b a")
            verify(row.activeFocus, "the focus left its row")
            keyClick(Qt.Key_Return)
            compare(last(t.app), "jump 1")
        }

        // No row moves under the pointer: the new one waits until it has left.
        function test_under_the_pointer_the_rows_stay() {
            var t = open({ status: on("c"), queue: queueOf(["a", "b", "c", "d"], 3) })
            toPast(t)
            var row = find(rowAt(t, 1), "song")
            var y = row.mapToItem(t.page, 0, 0).y
            mouseMove(row, row.width / 2, row.height / 2)
            wait(50)
            t.app.queue = queueOf(["a", "b", "c", "d"], 4)
            wait(50)
            compare(titles(t), "b a")
            compare(row.mapToItem(t.page, 0, 0).y, y)
            mouseClick(row)
            compare(last(t.app), "jump 1")
            mouseMove(t.page, 2, 2)
            tryVerify(function () { return titles(t) === "c b a" })
        }

        function test_jumping_back_takes_the_rows_above_away() {
            var t = open({ status: on("d"), queue: queueOf(["a", "b", "c", "d"], 4) })
            toPast(t)
            t.app.queue = queueOf(["a", "b", "c", "d"], 2)
            compare(titles(t), "a")
            compare(sides(t).currentIndex, 1)
        }

        // Nothing left before it (repeat all began again, or the first song again), or
        // another list: back to what comes.
        function test_it_goes_back_to_what_comes_data() {
            return [{ tag: "wrapped", queue: queueOf(["a", "b", "c"], 1), sides: false },
                    { tag: "new list", queue: queueOf(["x", "y", "z"], 12, null, 10), sides: true },
                    { tag: "cleared", queue: queueOf([], null), sides: false }]
        }
        function test_it_goes_back_to_what_comes(data) {
            var t = open({ status: on("c"), queue: queueOf(["a", "b", "c"], 3) })
            toPast(t)
            t.app.queue = data.queue
            compare(sides(t).currentIndex, 0)
            compare(sides(t).visible, data.sides)
        }

        function test_leaving_the_tab_opens_on_what_comes_again() {
            var t = open({ status: on("c"), queue: queueOf(["a", "b", "c"], 3) })
            toPast(t)
            t.page.visible = false
            t.page.visible = true
            compare(sides(t).currentIndex, 0)
        }

        function test_it_is_there_when_nothing_sounds_data() {
            return [
                { tag: "station", status: JSON.stringify({ song: null, position: 5, paused: false,
                      onAir: { id: "r", name: "R", state: "playing", title: "", why: "" } }), waits: 30 },
                { tag: "a mode's voices", status: JSON.stringify({ song: song("x"), position: 1, paused: false,
                      scene: true }), waits: 30 },
                { tag: "played to its end", status: JSON.stringify({ song: null, paused: false }), waits: null }]
        }
        function test_it_is_there_when_nothing_sounds(data) {
            var t = open({ status: data.status, queue: queueOf(["a", "b", "c"], 3, data.waits) })
            verify(sides(t).visible, "no switch")
            toPast(t)
            compare(titles(t), "b a")
            mouseClick(find(rowAt(t, 1), "song"))
            compare(last(t.app), "jump 1")
        }

        function test_the_keys_switch_and_the_reader_hears_how_many() {
            var t = open({ status: on("c"), queue: queueOf(["a", "b", "c", "d"], 3) })
            var bar = sides(t)
            compare(bar.names[0], t_("Als Nächstes, 1 Song", "Next, 1 song"))
            compare(bar.names[1], t_("Davor, 2 Songs", "Earlier, 2 songs"))
            bar.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Right)
            compare(titles(t), "b a")
            compare(find(rowAt(t, 0), "again").Accessible.name, t_("Als Nächstes spielen", "Play next"))
            compare(find(rowAt(t, 0), "song").Accessible.name, "Title b")
            keyClick(Qt.Key_Left)
            compare(titles(t), "d")
        }

        function test_the_head_fits_data() {
            return [{ tag: "narrow", width: 420 }, { tag: "wide", width: 620 }]
        }
        function test_the_head_fits(data) {
            var t = open({ status: on("c"), queue: queueOf(many(40), 3) }, data.width, 560)
            var parts = ["sides", "comingText", "saveQueue", "clear"].map(function (n) { return find(t.page, n) })
            parts.forEach(function (part) {
                var x = part.mapToItem(t.page, 0, 0).x
                verify(x >= 0 && x + part.width <= data.width, part.objectName + " at " + x + " + " + part.width)
            })
            verify(!sides(t).moreAfter && !sides(t).moreBefore, "a tab is hidden")
            verify(!parts[1].truncated, "cut: " + parts[1].text)
        }

        // 2000 songs before: opening and a new song stay far under a frame's worth of notice.
        function test_a_long_past_is_quick() {
            var ids = many(2002)
            var t = open({ status: on("s2000"), queue: queueOf(ids, 2001) }, 460, 560)
            var opened = Date.now()
            choosePast(t)
            opened = Date.now() - opened
            compare(list(t).count, 2000)
            var next = queueOf(ids, 2002)
            var changed = Date.now()
            t.app.queue = next
            changed = Date.now() - changed
            compare(list(t).count, 2001)
            console.log("2000 before: opened in " + opened + " ms, next song in " + changed + " ms")
            verify(opened < 500, opened + " ms")
            verify(changed < 200, changed + " ms")
        }

        // Scrolled down the past, a new song does not move what is read.
        function test_scrolled_down_the_view_stays() {
            var ids = many(80)
            var t = open({ status: on("s60"), queue: queueOf(ids, 61) }, 460, 560)
            choosePast(t)
            list(t).positionViewAtIndex(30, ListView.Beginning)
            list(t).forceLayout()
            var row = rowAt(t, 32)
            var y = row.mapToItem(t.page, 0, 0).y
            t.app.queue = queueOf(ids, 62)
            list(t).forceLayout()
            compare(Math.round(row.mapToItem(t.page, 0, 0).y), Math.round(y))
        }
    }
}
