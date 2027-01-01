import QtQuick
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
