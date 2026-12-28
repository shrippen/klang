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
            // Where an earlier test left the pointer, it would rest over this page's rows.
            mouseMove(page, 1, 1)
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

        // `queueOf`, with the entry `key` marked as not playable.
        function marked(ids, playing, key) {
            var queue = JSON.parse(queueOf(ids, playing))
            queue.entries[key - 1].broken = true
            return JSON.stringify(queue)
        }

        // Repeat all marks a song that already stands before: the row says so, and stays.
        function test_a_row_is_marked_broken_where_it_stands_data() {
            return [{ tag: "as it is", hover: false }, { tag: "under the pointer", hover: true }]
        }
        function test_a_row_is_marked_broken_where_it_stands(data) {
            var t = open({ status: on("c"), queue: queueOf(["a", "b", "c", "d"], 3) })
            toPast(t)
            var slot = rowAt(t, 1)
            var row = find(slot, "song")
            if (data.hover) {
                mouseMove(row, row.width / 2, row.height / 2)
                wait(50)
            }
            t.app.queue = marked(["a", "b", "c", "d"], 3, 1)
            compare(row.subtitle, t_("Nicht abspielbar", "Cannot be played"))
            compare(rowAt(t, 1), slot, "the list was made anew")
            // Also while the next song waits for the pointer to leave.
            t.app.queue = marked(["a", "b", "c", "d"], 4, 2)
            compare(find(rowAt(t, data.hover ? 0 : 1), "song").subtitle, t_("Nicht abspielbar", "Cannot be played"))
        }

        // Only new rows wait for the pointer: a jump back takes rows away at once.
        function test_under_the_pointer_a_jump_back_shows_at_once() {
            var t = open({ status: on("d"), queue: queueOf(["a", "b", "c", "d"], 4) })
            toPast(t)
            var row = find(rowAt(t, 1), "song")
            mouseMove(row, row.width / 2, row.height / 2)
            wait(50)
            t.app.queue = queueOf(["a", "b", "c", "d"], 3)
            compare(titles(t), "b a")
        }

        function test_home_shows_what_comes() {
            var t = open({ status: on("c"), queue: queueOf(["a", "b", "c"], 3) })
            toPast(t)
            t.page.home()
            verify(!t.page.showsPast)
        }

        // The switch stays where it was tapped.
        function test_switching_keeps_the_view() {
            var t = open({ status: on("s40"), queue: queueOf(many(80), 41) }, 460, 560)
            var view = list(t)
            // The page still places its top.
            wait(100)
            view.forceLayout()
            view.contentY += sides(t).mapToItem(t.page, 0, 0).y - 100
            waitForRendering(t.page)
            var y = Math.round(sides(t).mapToItem(t.page, 0, 0).y)
            compare(y, 100)
            mouseClick(sides(t).tabAt(1))
            view.forceLayout()
            waitForRendering(t.page)
            compare(Math.round(sides(t).mapToItem(t.page, 0, 0).y), y)
            mouseClick(sides(t).tabAt(0))
            view.forceLayout()
            waitForRendering(t.page)
            compare(Math.round(sides(t).mapToItem(t.page, 0, 0).y), y)
        }

        // The first song again: the switch goes, and the keys do not stay on it.
        function test_the_keys_leave_a_switch_that_goes_data() {
            var ids = ["a", "b", "c"]
            return [{ tag: "first song again", queue: queueOf(ids, 1), status: on("a"), to: "play" },
                    { tag: "cleared", queue: queueOf([], null), status: "{}", to: "toAlbums" }]
        }
        function test_the_keys_leave_a_switch_that_goes(data) {
            var t = open({ status: on("c"), queue: queueOf(["a", "b", "c"], 3) })
            var bar = sides(t)
            bar.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Right)
            verify(t.page.showsPast)
            t.app.status = data.status
            t.app.queue = data.queue
            var to = find(t.page, data.to)
            tryVerify(function () { return to.activeFocus }, 1000, "the focus is not on " + data.to)
            verify(to.visible)
            keyClick(Qt.Key_Right)
            verify(!t.page.showsPast)
        }

        // Nothing before: nothing to switch to, also for one who asks.
        function test_nothing_before_is_never_shown() {
            var t = open({ status: on("a"), queue: queueOf(["a", "b"], 1) })
            sides(t).select(1)
            verify(!t.page.showsPast)
            compare(titles(t), "b")
            t.app.queue = queueOf(["a", "b"], 2)
            compare(sides(t).currentIndex, 0)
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
