import QtQuick
import QtQuick.Window
import QtTest
import "../comingqueue.js" as Coming
import "../diary.js" as Days

// Long lists scroll without making each row anew, show a bar to grab, and jump by Home and End.
Item {
    id: root
    width: 460
    height: 700

    ListModel { id: model }

    TestCase {
        name: "LongLists"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component nowMaker: Qt.createComponent(Qt.resolvedUrl("../NowTab.qml"))
        property Component playlistMaker: Qt.createComponent(Qt.resolvedUrl("../PlaylistView.qml"))
        property Component diaryMaker: Qt.createComponent(Qt.resolvedUrl("../Diary.qml"))
        property Component gridMaker: Qt.createComponent(Qt.resolvedUrl("../AlbumGrid.qml"))

        readonly property int many: 400

        function song(i) {
            return { id: "s" + i, title: "Title " + i, artist: "Ada", album: "Album", duration: 100, cover: null }
        }
        function songs(n) {
            return Array.from({ length: n }, function (none, i) { return song(i) })
        }
        function entries(n) {
            return songs(n).map(function (s, i) { return { key: i + 1, broken: false, next: false, song: s } })
        }
        function made(maker, props) {
            var app = createTemporaryObject(fakeMaker, root)
            var item = createTemporaryObject(maker, root, Object.assign({ app: app, width: root.width,
                                                                          height: root.height }, props || {}))
            verify(item, maker.errorString())
            waitForRendering(item)
            mouseMove(item, 1, 1)
            return { app: app, page: item }
        }

        // The queue of `n` songs, the one at `playing` on.
        function queue(n, playing) {
            var t = made(nowMaker)
            var key = playing || 1
            t.app.status = JSON.stringify({ song: song(key - 1), position: 10, length: 100, paused: true })
            t.app.queue = JSON.stringify({ playing: key, waits: null, entries: entries(n) })
            t.list = findChild(t.page, "coming")
            t.list.forceLayout()
            waitForRendering(t.page)
            // The page goes to its top a turn after its head is built.
            wait(50)
            return t
        }
        function playlist(n) {
            var t = made(playlistMaker, { playlistId: "p1" })
            t.app.playlist = JSON.stringify({ id: "p1", name: "All", comment: "", count: n, duration: 100 * n,
                                              cover: null, readonly: false, songs: songs(n) })
            t.app.end("playlist", "ok")
            t.list = findChild(t.page, "songs")
            t.list.forceLayout()
            return t
        }
        function diary(n) {
            var t = made(diaryMaker)
            var from = Days.spans(new Date())[0][0]
            var runs = songs(n).map(function (s, i) {
                return { kind: "song", songs: [Object.assign({ at: from + n - i, albumId: "x" }, s)] }
            })
            t.app.diary = JSON.stringify({ missing: null, days: [{ from: from, runs: runs }] })
            t.app.end("diary", "ok")
            t.list = findChild(t.page, "diaryList")
            t.list.forceLayout()
            return t
        }
        function grid(n) {
            var albums = Array.from({ length: n }, function (none, i) {
                return { id: "a" + i, name: "Album " + i, artist: "Ada", cover: null }
            })
            var t = made(gridMaker, { albums: albums })
            t.list = t.page
            t.list.forceLayout()
            return t
        }

        // Past the head, with item `index` at the top of the view.
        function into(t, index) {
            t.list.positionViewAtIndex(index, ListView.Beginning)
            t.list.forceLayout()
        }

        // How many different delegates show up over `steps` screens down.
        function delegatesOver(list, steps) {
            var seen = []
            for (var i = 0; i < steps; i++) {
                list.contentY += list.height
                list.forceLayout()
                var children = list.contentItem.children
                for (var c = 0; c < children.length; c++) {
                    if (children[c].height > 0 && children[c].visible && seen.indexOf(children[c]) < 0) {
                        seen.push(children[c])
                    }
                }
                wait(0)
            }
            return seen.length
        }

        function test_scrolling_reuses_the_rows_data() {
            return [{ tag: "queue", open: queue }, { tag: "playlist", open: playlist },
                    { tag: "diary", open: diary }, { tag: "albums", open: grid }]
        }
        function test_scrolling_reuses_the_rows(data) {
            var t = data.open(many)
            into(t, 40)
            var screen = delegatesOver(t.list, 1)
            var all = delegatesOver(t.list, 10)
            verify(all < 2 * screen, all + " delegates for " + screen + " in sight")
        }

        function test_a_long_list_has_a_bar_to_grab_data() {
            return test_scrolling_reuses_the_rows_data()
        }
        function test_a_long_list_has_a_bar_to_grab(data) {
            var t = data.open(many)
            var bar = findChild(t.list, "kanteScrollBar")
            verify(bar, "no bar")
            tryCompare(bar, "visible", true)
            verify(bar.width > 0)
            var handle = findChild(bar, "kanteScrollHandle")
            verify(handle.height < bar.height / 2, "the handle says nothing of the length")

            // Right of the rows and their buttons.
            var left = bar.mapToItem(t.page, 0, 0).x
            var children = t.list.contentItem.children
            for (var i = 0; i < children.length; i++) {
                // A grid's cell holds the gap beside its tile too.
                var row = findChild(children[i], "album") || children[i]
                verify(row.mapToItem(t.page, row.width, 0).x <= left + 0.5, "the bar covers a row")
            }

            var x = bar.width / 2
            var from = handle.y + handle.height / 2
            mouseDrag(bar, x, from, 0, bar.height)
            tryCompare(t.list, "atYEnd", true)
            mouseDrag(bar, x, handle.y + handle.height / 2, 0, -bar.height)
            tryCompare(t.list, "atYBeginning", true)
        }

        function test_a_short_list_has_none_data() {
            return test_scrolling_reuses_the_rows_data()
        }
        function test_a_short_list_has_none(data) {
            // Tall: the queue's head alone fills a window.
            root.height = 1600
            var t = data.open(2)
            root.height = 700
            var bar = findChild(t.list, "kanteScrollBar")
            verify(bar, "no bar")
            wait(50)
            verify(!bar.visible)
        }

        function test_end_and_home_jump() {
            var t = queue(many)
            t.list.itemAtIndex(1).takeKeys()
            keyClick(Qt.Key_End)
            tryCompare(t.list, "atYEnd", true)
            keyClick(Qt.Key_Home)
            tryCompare(t.list, "atYBeginning", true)
        }

        // A reused row is another song's: neither the keys nor a tick stay with it.
        function test_keys_leave_a_row_that_is_reused() {
            var t = queue(many)
            t.list.itemAtIndex(1).takeKeys()
            delegatesOver(t.list, 10)
            keyClick(Qt.Key_Space)
            compare(t.app.count("jump"), 0)
        }
        function test_a_tick_leaves_a_row_that_is_reused_data() {
            return [{ tag: "earlier", open: function () {
                         var t = queue(many, many)
                         findChild(t.page, "sides").select(1)
                         t.list.forceLayout()
                         return t
                     }, button: "again", done: "checkmark" },
                    { tag: "playlist", open: function () { return playlist(many) }, button: "add", done: "checkmark" }]
        }
        function test_a_tick_leaves_a_row_that_is_reused(data) {
            var t = data.open()
            t.list.positionViewAtIndex(1, ListView.Center)
            t.list.forceLayout()
            waitForRendering(t.page)
            var first = findChild(t.list.itemAtIndex(1), data.button)
            first.clicked()
            compare(first.icon.name, data.done)
            for (var i = 0; i < 10; i++) {
                delegatesOver(t.list, 1)
                var children = t.list.contentItem.children
                for (var c = 0; c < children.length; c++) {
                    var button = findChild(children[c], data.button)
                    var other = children[c].visible && t.list.itemAtIndex(1) !== children[c]
                    verify(!button || !other || button.icon.name !== data.done, "a tick on another song")
                }
            }
        }

        // The middle of `item`, in the page's coordinates.
        function middle(t, item) {
            return item.mapToItem(t.page, item.width / 2, item.height / 2)
        }
        // Scrolls row by row until the item of `held` lies under `at` again, as another song's.
        function comeAround(t, held, at) {
            var was = middle(t, held).y
            for (var i = 0; i < 200; i++) {
                t.list.contentY += held.height
                t.list.forceLayout()
                if (i > 20 && held.visible && Math.abs(middle(t, held).y - was) < held.height / 2) {
                    return true
                }
            }
            return false
        }

        // A press held while the wheel turns is not a tap on the song that arrives under it.
        function test_a_held_press_is_dropped_with_its_row_data() {
            return [{ tag: "queue", open: queue, part: "song" },
                    { tag: "remove", open: queue, part: "remove" },
                    { tag: "playlist", open: playlist, part: "" },
                    { tag: "add", open: playlist, part: "add" },
                    { tag: "diary", open: diary, part: "" },
                    { tag: "albums", open: grid, part: "album" }]
        }
        function test_a_held_press_is_dropped_with_its_row(data) {
            var t = data.open(many)
            into(t, 40)
            var slot = t.list.itemAtIndex(43)
            var item = data.part ? findChild(slot, data.part) : slot
            var at = data.part === "song" || data.part === "" ? item.mapToItem(t.page, 60, item.height / 2)
                                                              : middle(t, item)
            var picked = 0
            if (data.tag === "albums") {
                t.page.picked.connect(function () { picked++ })
            }
            mousePress(t.page, at.x, at.y)
            var around = comeAround(t, slot, at)
            mouseRelease(t.page, at.x, at.y)
            var acted = t.app.calls.filter(function (c) {
                return ["jump", "queueRemove", "queueAdd", "playFrom"].indexOf(c.kind) >= 0
            })
            verify(around, "the row did not come around")
            compare(acted.length + picked, 0)
        }

        // Far down, every row is a reused one: each shows its song and acts on it.
        function far(t) {
            delegatesOver(t.list, 5)
            t.list.forceLayout()
            var index = t.list.indexAt(t.list.contentX + 60, t.list.contentY + t.list.height / 2)
            verify(index > 20)
            return { index: index, slot: t.list.itemAtIndex(index) }
        }
        function lastCall(t) {
            var call = t.app.calls[t.app.calls.length - 1]
            return call.kind + " " + call.args.join(" ")
        }
        function test_a_reused_queue_row_acts_on_its_song() {
            var t = queue(many)
            var row = far(t)
            // Row 0 is the song after the one on: "Title 1", key 2.
            var number = row.index + 1
            var song = findChild(row.slot, "song")
            compare(song.text, "Title " + number)
            song.clicked()
            compare(lastCall(t), "jump " + (number + 1))
            findChild(row.slot, "remove").clicked()
            compare(lastCall(t), "queueRemove " + (number + 1))
        }
        function test_a_reused_earlier_row_acts_on_its_song() {
            var t = queue(many, many)
            findChild(t.page, "sides").select(1)
            t.list.forceLayout()
            waitForRendering(t.page)
            var row = far(t)
            // Newest first.
            var number = many - 2 - row.index
            compare(findChild(row.slot, "song").text, "Title " + number)
            findChild(row.slot, "again").clicked()
            compare(lastCall(t), "queueAdd [\"s" + number + "\"] next")
        }
        function test_a_reused_playlist_row_acts_on_its_song() {
            var t = playlist(many)
            var row = far(t)
            compare(row.slot.text, "Title " + row.index)
            findChild(row.slot, "add").clicked()
            compare(lastCall(t), "queueAdd [\"s" + row.index + "\"] end")
            findChild(row.slot, "heart").clicked()
            compare(lastCall(t), "star song s" + row.index)
            var menu = findChild(row.slot, "songMenu")
            findChild(menu.contentItem, "removeSong").triggered()
            compare(lastCall(t), "removeFromPlaylist p1 " + row.index + " s" + row.index)
        }
        function test_a_reused_diary_row_acts_on_its_song() {
            var t = diary(many)
            var row = far(t)
            compare(row.slot.text, "Title " + row.index)
            row.slot.clicked()
            var args = t.app.calls[t.app.calls.length - 1].args
            compare(JSON.parse(args[0])[args[1]], "s" + row.index)
        }
        function test_a_reused_album_tile_picks_its_album() {
            var t = grid(many)
            var row = far(t)
            var picked = ""
            t.page.picked.connect(function (id) { picked = id })
            var tile = findChild(row.slot, "album")
            compare(tile.text, "Album " + row.index)
            tile.clicked()
            compare(picked, "a" + row.index)
        }

        // The handle of row `index`, picked up and moved by `dy`.
        function pickUp(t, index, dy) {
            var slot = t.list.itemAtIndex(index)
            var handle = findChild(slot, "handle")
            var at = middle(t, handle)
            t.hand = { x: at.x, y: at.y, key: slot.key }
            mousePress(t.page, at.x, at.y)
            carry(t, dy)
            verify(t.page.dragging, "not picked up")
        }
        function carry(t, dy) {
            var steps = 5
            for (var i = 1; i <= steps; i++) {
                mouseMove(t.page, t.hand.x, t.hand.y + dy * i / steps, -1, Qt.LeftButton)
            }
            t.hand.y += dy
        }
        function letGo(t) {
            mouseRelease(t.page, t.hand.x, t.hand.y)
        }
        function moved(t) {
            return t.app.calls.filter(function (c) { return c.kind === "queueMove" }).map(function (c) { return c.args[0] })
        }

        // The wheel turns under a dragged song: no other song is moved.
        function test_a_dragged_song_stays_in_the_hand_over_the_wheel() {
            var t = queue(many)
            t.list.positionViewAtIndex(20, ListView.Beginning)
            t.list.forceLayout()
            pickUp(t, 22, 60)
            var key = t.hand.key
            // The wheel alone, then the hand stirs: up, and down again.
            for (var i = 0; i < 40; i++) {
                t.list.contentY += 96
                t.list.forceLayout()
            }
            carry(t, -40)
            carry(t, 100)
            letGo(t)
            var keys = moved(t)
            verify(keys.length > 0)
            verify(keys.every(function (k) { return k === key }), "moved " + keys.join(",") + ", held " + key)
            verify(!t.page.dragging)
        }
        // Held at the edge, the list rolls on by itself and takes the song along.
        function test_a_song_is_dragged_far_at_the_edge() {
            var t = queue(many)
            t.list.positionViewAtIndex(20, ListView.Beginning)
            t.list.forceLayout()
            var from = t.list.contentY
            pickUp(t, 21, 60)
            // Down to the window's edge.
            carry(t, root.height - 2 - t.hand.y)
            wait(1500)
            letGo(t)
            verify(t.list.contentY > from + 300, "rolled " + (t.list.contentY - from))
            var keys = moved(t)
            verify(keys.every(function (k) { return k === t.hand.key }), "moved " + keys.join(","))
            verify(keys.length > 5)
        }
        // However the drag ends, the list takes the queue's word again.
        function test_a_drag_cut_short_data() {
            return [{ tag: "removed", cut: function (t) {
                         var left = entries(many).filter(function (e) { return e.key !== t.hand.key })
                         t.app.queue = JSON.stringify({ playing: 1, waits: null, entries: left })
                     } },
                    { tag: "other side", cut: function (t) {
                         t.app.queue = JSON.stringify({ playing: 3, waits: null, entries: entries(many) })
                         findChild(t.page, "sides").select(1)
                     } },
                    { tag: "hidden", cut: function (t) { t.page.visible = false } },
                    { tag: "window", cut: function (t) {
                         var other = createTemporaryObject(otherWindow, null)
                         other.requestActivate()
                         tryCompare(other, "active", true)
                     } }]
        }
        function test_a_drag_cut_short(data) {
            var t = queue(many, 2)
            into(t, 10)
            pickUp(t, 12, 60)
            data.cut(t)
            tryCompare(t.page, "dragging", false)
            var said = t.app.count("queueMove")
            carry(t, 100)
            letGo(t)
            compare(t.app.count("queueMove"), said)
            t.app.queue = JSON.stringify({ playing: 2, waits: null, entries: entries(5) })
            t.page.visible = true
            findChild(t.page, "sides").select(0)
            tryCompare(t.list, "count", 3)
        }
        property Component otherWindow: Component { Window { visible: true; width: 50; height: 50 } }

        // The key of the row that has the keys, or -1.
        function keysAt(t) {
            for (var p = t.page.Window.activeFocusItem; p; p = p.parent) {
                if (p.objectName === "row") {
                    return p.key
                }
            }
            return -1
        }
        // Picking a song up makes its row current: the keys stay where they were.
        function test_picking_up_leaves_the_keys() {
            var t = queue(many)
            into(t, 10)
            t.list.itemAtIndex(11).takeKeys()
            var key = keysAt(t)
            pickUp(t, 14, 60)
            letGo(t)
            compare(keysAt(t), key)
            keyClick(Qt.Key_Space)
            compare(lastCall(t), "jump " + key)
        }
        // Far down, as near the top: a row taken out by keys leaves them to its neighbour.
        function test_the_keys_go_to_the_neighbour_far_down() {
            var t = queue(many)
            into(t, 20)
            var slot = t.list.itemAtIndex(26)
            var key = slot.key
            findChild(slot, "remove").forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Space)
            compare(lastCall(t), "queueRemove " + key)
            var left = entries(many).filter(function (e) { return e.key !== key })
            t.app.queue = JSON.stringify({ playing: 1, waits: null, entries: left })
            wait(500)
            compare(keysAt(t), key + 1)
        }

        // A song gone by must not cost a look through the whole queue for every row.
        function test_a_song_gone_by_costs_less_than_the_first_look() {
            var all = entries(20000)
            model.clear()
            var start = Date.now()
            Coming.sync(model, all)
            var first = Date.now() - start
            Coming.sync(model, all.slice(1))
            var next = Date.now() - start - first
            verify(next < 4 * first, "first " + first + " ms, next " + next + " ms")
        }
    }
}
