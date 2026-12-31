import QtQuick
import QtTest

// The mode "Linie": the queue as a railway line. It holds the queue, never a scene.
Item {
    id: root
    width: 1100
    height: 760

    ModeCase {
        name: "Linie"
        host: root

        readonly property real start: new Date(2026, 0, 1, 3, 0, 0).getTime() / 1000

        function song(i, id) {
            return { id: id || "s" + i, title: "Title " + i, artist: "Artist " + i, duration: 200, bpm: 100 }
        }
        function queueOf(keys, playing) {
            var entries = keys.map(function (k) { return { key: k, broken: false, next: false, song: song(k) } })
            return JSON.stringify({ playing: playing, waits: null, entries: entries })
        }
        function status(paused) {
            return JSON.stringify({ song: song(3), position: 50, length: 200, paused: paused === true })
        }

        // Keys 1..6, the third playing, 50 s gone, at 03:00.
        function ride(width, height) {
            var m = open("Linie", { queue: queueOf([1, 2, 3, 4, 5, 6], 3), status: status() })
            m.page.width = width || root.width
            m.page.height = height || root.height
            m.page.now = start
            waitForRendering(m.page)
            return m
        }
        function find(m, name) {
            var item = findChild(m.page, name)
            verify(item, name)
            return item
        }
        function said(app) {
            return app.calls.filter(function (c) { return c.kind.indexOf("queue") === 0 || c.kind === "jump" })
                .map(function (c) { return c.kind + " " + c.args.join(",") }).join("; ")
        }
        // Drags the stop `key` by (dx, dy) from its square.
        function pull(m, name, dx, dy) {
            var item = find(m, name)
            var x = item.width / 2
            var y = item.height / 2
            mousePress(item, x, y)
            // In steps: the item moves along under the pointer.
            var from = item.mapToItem(root, x, y)
            for (var i = 1; i <= 8; i++) {
                mouseMove(root, from.x + dx * i / 8, from.y + dy * i / 8)
            }
            return function () { mouseRelease(root, from.x + dx, from.y + dy) }
        }
        function span(m, a, b) {
            return find(m, "grip" + b).mapToItem(root, 0, 0).x - find(m, "grip" + a).mapToItem(root, 0, 0).x
        }

        // The window brings the queue back (tst_ambience), not the page.
        function test_opening_sends_nothing() {
            var m = ride()
            compare(m.app.count("toQueue"), 0)
            compare(said(m.app), "")
        }

        function test_stops_show_the_time_they_begin() {
            var m = ride()
            compare(find(m, "label4").text, "03:02 Title 4")
            compare(find(m, "label5").text, "03:05 Title 5")
            verify(find(m, "signEnd").text.indexOf("03:12") >= 0, find(m, "signEnd").text)
            verify(find(m, "signEnd").text.indexOf("3 ") >= 0, find(m, "signEnd").text)
            verify(find(m, "signNext").text.indexOf("Title 4") >= 0, find(m, "signNext").text)
            compare(find(m, "signIn").text, m.page.t("in 2:30", "in 2:30"))
        }

        // A station is on: the queue waits at 40 s of song 3, the station's seconds are not a place in it.
        function test_under_a_station_the_train_stands_without_times() {
            var m = ride()
            var entries = JSON.parse(queueOf([1, 2, 3, 4, 5, 6], 3)).entries
            m.app.queue = JSON.stringify({ playing: 3, waits: 40, entries: entries })
            m.app.status = JSON.stringify({ song: null, position: 130, length: null, paused: false,
                                            onAir: { id: "r", name: "R", state: "playing", title: "", why: "" } })
            waitForRendering(m.page)
            compare(m.page.position, 40)
            verify(!find(m, "signIn").visible)
            compare(find(m, "label4").text, "--:-- Title 4")
            verify(find(m, "signEnd").text.indexOf("--:--") >= 0, find(m, "signEnd").text)
            verify(find(m, "signNext").text.indexOf(m.page.t("Sender", "station")) >= 0, find(m, "signNext").text)
            compare(find(m, "ride").running, false)
        }

        function test_the_sign_says_how_the_station_is() {
            var m = ride()
            var said = function (state) {
                m.app.status = JSON.stringify({ song: null, position: 1, paused: state === "paused",
                                                onAir: { id: "r", name: "R", state: state, title: "", why: "" } })
                return find(m, "signNext").text
            }
            compare(said("paused"), m.page.t("Ein Sender ist angehalten: der Zug wartet", "A station is paused: the train waits"))
            compare(said("failed"), m.page.t("Ein Sender ist ausgefallen: der Zug wartet", "A station has failed: the train waits"))
        }

        function test_a_tap_jumps() {
            var m = ride()
            mouseClick(find(m, "grip5"))
            compare(said(m.app), "jump 5")
            mouseClick(find(m, "grip1"))
            compare(said(m.app), "jump 5; jump 1")
        }

        function test_a_drag_moves_a_stop_along_the_line() {
            var m = ride()
            pull(m, "grip6", -span(m, 4, 6) - 20, 0)()
            compare(said(m.app), "queueMove 6,4")
            pull(m, "grip4", span(m, 4, 6) + 40, 0)()
            compare(said(m.app), "queueMove 6,4; queueMove 4,-1")
        }

        function test_off_the_line_removes_and_undo_puts_it_back() {
            var m = ride()
            pull(m, "grip5", 0, 180)()
            compare(said(m.app), "queueRemove 5")
            m.app.queue = queueOf([1, 2, 3, 4, 6], 3)
            var toast = find(m, "linieUndo")
            verify(toast.shown)
            toast.actionTriggered()
            compare(said(m.app), 'queueRemove 5; queueAdd ["s5"],end')
            var back = JSON.parse(queueOf([1, 2, 3, 4, 6, 7], 3))
            back.entries[5].song = song(5)
            m.app.queue = JSON.stringify(back)
            compare(said(m.app), 'queueRemove 5; queueAdd ["s5"],end; queueMove 7,6')
        }

        function test_the_terminus_left_removes_those_beyond() {
            var m = ride()
            var drop = pull(m, "terminus", -2 * span(m, 5, 6) - 40, 0)
            verify(find(m, "stop6").opacity < 0.5, "not dim while dragged")
            compare(said(m.app), "")
            drop()
            compare(said(m.app), "queueRemove 5; queueRemove 6")
            find(m, "linieUndo").actionTriggered()
            compare(said(m.app), 'queueRemove 5; queueRemove 6; queueAdd ["s5","s6"],end')
        }

        function catalog(n) {
            var out = []
            for (var i = 1; i <= n; i++) {
                out.push({ id: "s" + i, title: "Title " + i, artist: "X", duration: 200, energy: 0.5, valence: 0.5, bpm: 100 })
            }
            return JSON.stringify(out)
        }

        function test_the_terminus_right_adds_songs_up_to_the_time() {
            var m = ride()
            m.app.catalog = catalog(12)
            m.app.end("catalog", "ok", "")
            var length = m.page.endT
            var drop = pull(m, "terminus", 1, 0)
            drop()
            compare(said(m.app), "")
            // Two songs and a half further.
            var k = m.page.plan.k
            pull(m, "terminus", 500 * k, 0)()
            compare(m.page.endT, length)
            compare(said(m.app), 'queueAdd ["s7","s8","s9"],end')
        }

        function test_keys() {
            var m = ride()
            m.app.catalog = catalog(12)
            m.app.end("catalog", "ok", "")
            compare(m.page.selected, 3)
            keyClick(Qt.Key_Right)
            keyClick(Qt.Key_Right)
            compare(m.page.selected, 5)
            keyClick(Qt.Key_Return)
            keyClick(Qt.Key_Left, Qt.ShiftModifier)
            keyClick(Qt.Key_Right, Qt.ShiftModifier)
            compare(said(m.app), "jump 5; queueMove 5,4; queueMove 5,-1")
            keyClick(Qt.Key_Delete)
            keyClick(Qt.Key_Plus)
            keyClick(Qt.Key_Minus)
            compare(said(m.app), 'jump 5; queueMove 5,4; queueMove 5,-1; queueRemove 5; queueAdd ["s7"],end; queueRemove 6')
        }

        // The queue shows an added song only after a while.
        function test_plus_twice_adds_two_songs() {
            var m = ride()
            m.app.catalog = catalog(12)
            m.app.end("catalog", "ok", "")
            keyClick(Qt.Key_Plus)
            keyClick(Qt.Key_Plus)
            compare(said(m.app), 'queueAdd ["s7"],end; queueAdd ["s8"],end')
        }

        // Keys 1.. holding the songs of these numbers, the third playing.
        function holding(keys, numbers) {
            var entries = keys.map(function (k, i) { return { key: k, broken: false, next: false, song: song(numbers[i]) } })
            return JSON.stringify({ playing: 3, waits: null, entries: entries })
        }

        function test_the_note_says_why_no_song_joins_data() {
            return [{ tag: "loading", outcome: "", de: "lädt noch", en: "still loading" },
                    { tag: "failed", outcome: "failed", de: "gone", en: "gone" },
                    { tag: "empty", outcome: "empty", de: "keine analysierten", en: "no analysed" }]
        }
        function test_the_note_says_why_no_song_joins(data) {
            var m = ride()
            if (data.outcome !== "") {
                m.app.end("catalog", data.outcome, "gone")
            }
            keyClick(Qt.Key_Plus)
            verify(m.page.note.indexOf(m.page.t(data.de, data.en)) >= 0, m.page.note)
        }

        // Nothing is queued up for later, and the note does not outlive the load.
        function test_a_wish_while_loading_is_not_kept() {
            var m = ride()
            keyClick(Qt.Key_Plus)
            m.app.catalog = catalog(12)
            m.app.end("catalog", "ok", "")
            compare(said(m.app), "")
            compare(m.page.note, "")
        }

        function test_delete_on_the_song_playing_keeps_the_choice() {
            var m = ride()
            keyClick(Qt.Key_Delete)
            compare(said(m.app), "")
            compare(m.page.selected, 3)
        }

        function test_a_passed_stop_moves_only_ahead_of_the_train() {
            var m = ride()
            pull(m, "grip2", 14, 0)()
            compare(said(m.app), "")
            pull(m, "grip2", span(m, 2, 4) + 20, 0)()
            compare(said(m.app), "queueMove 2,5")
        }

        function test_repeat_one_promises_the_same_song_and_no_times() {
            var m = ride()
            var again = JSON.parse(status())
            again.repeat = "one"
            m.app.status = JSON.stringify(again)
            verify(find(m, "signNext").text.indexOf("Title 3") >= 0, find(m, "signNext").text)
            compare(find(m, "signIn").text, "in 2:30")
            verify(find(m, "signEnd").text.indexOf("--:--") >= 0, find(m, "signEnd").text)
            compare(find(m, "label4").text, "--:-- Title 4")
            compare(find(m, "beyond").text, m.page.t("danach dasselbe Lied noch einmal", "then the same song again"))
            again.repeat = "all"
            m.app.status = JSON.stringify(again)
            compare(find(m, "label4").text, "03:02 Title 4")
            compare(find(m, "beyond").text, m.page.t("danach von vorn", "then from the start again"))
        }

        function test_one_undo_puts_back_all_taken_while_it_is_up() {
            var m = ride()
            pull(m, "grip5", 0, 180)()
            m.app.queue = holding([1, 2, 3, 4, 6], [1, 2, 3, 4, 6])
            waitForRendering(m.page)
            pull(m, "grip4", 0, 180)()
            m.app.queue = holding([1, 2, 3, 6], [1, 2, 3, 6])
            find(m, "linieUndo").actionTriggered()
            compare(said(m.app), 'queueRemove 5; queueRemove 4; queueAdd ["s4","s5"],end')
            m.app.queue = holding([1, 2, 3, 6, 7, 8], [1, 2, 3, 6, 4, 5])
            compare(said(m.app), 'queueRemove 5; queueRemove 4; queueAdd ["s4","s5"],end; queueMove 7,6; queueMove 8,6')
        }

        // The last song, then one before it, before the queue shows either.
        function test_undo_does_not_wait_for_the_queue() {
            var m = ride()
            keyClick(Qt.Key_Minus)
            pull(m, "grip4", 0, 180)()
            find(m, "linieUndo").actionTriggered()
            compare(said(m.app), 'queueRemove 6; queueRemove 4; queueAdd ["s4","s6"],end')
            m.app.queue = holding([1, 2, 3, 5, 7, 8], [1, 2, 3, 5, 4, 6])
            compare(said(m.app), 'queueRemove 6; queueRemove 4; queueAdd ["s4","s6"],end; queueMove 7,5')
        }

        function test_after_the_toast_a_removal_starts_afresh() {
            var m = ride()
            pull(m, "grip5", 0, 180)()
            m.app.queue = holding([1, 2, 3, 4, 6], [1, 2, 3, 4, 6])
            waitForRendering(m.page)
            find(m, "linieUndo").hide()
            pull(m, "grip4", 0, 180)()
            find(m, "linieUndo").actionTriggered()
            compare(said(m.app), 'queueRemove 5; queueRemove 4; queueAdd ["s4"],end')
        }

        // The note stands behind the terminus, with a long queue out of sight.
        function test_the_map_shows_why_plus_adds_nothing() {
            var m = ride()
            var keys = []
            for (var i = 1; i <= 40; i++) {
                keys.push(i)
            }
            m.app.queue = queueOf(keys, 3)
            waitForRendering(m.page)
            keyClick(Qt.Key_Plus)
            var note = find(m, "beyond")
            verify(m.page.note !== "")
            var x = note.mapToItem(m.page, 0, 0).x
            verify(x >= 0 && x + note.width <= m.page.width, x)
        }

        function test_stops_are_named_for_the_ear() {
            var m = ride()
            compare(find(m, "grip5").Accessible.name,
                    m.page.t("Halt 2, 03:05, Title 5, Artist 5", "Stop 2, 03:05, Title 5, Artist 5"))
        }

        function test_tab_reaches_the_terminus_and_its_arrows_move_it() {
            var m = ride()
            var end = find(m, "terminus")
            for (var i = 0; i < 6 && !end.activeFocus; i++) {
                keyClick(Qt.Key_Tab)
            }
            verify(end.activeFocus)
            keyClick(Qt.Key_Left)
            compare(said(m.app), "queueRemove 6")
        }

        // How far apart the baselines of two labels at `angle` degrees lie, their stops `gap`
        // apart. Above a label's height they cannot overlap.
        function clearance(gap, angle) {
            return gap * Math.sin(angle * Math.PI / 180)
        }

        function test_labels_do_not_overlap() {
            var m = ride()
            var entries = JSON.parse(m.app.queue).entries
            entries.forEach(function (e) { e.song.duration = e.key === 6 ? 4000 : 20 })
            m.app.queue = JSON.stringify({ playing: 3, waits: null, entries: entries })
            waitForRendering(m.page)
            for (var key = 2; key <= 6; key++) {
                var room = clearance(span(m, key - 1, key), find(m, "label" + key).rotation)
                verify(room >= find(m, "label" + key).height, key + ": " + room)
            }
        }

        function test_paused_the_landscape_stands() {
            var m = ride()
            var carriage = find(m, "carriage")
            tryVerify(function () { return carriage.distance > 0 })
            m.app.status = status(true)
            tryVerify(function () { return !carriage.running }, 1000)
            var at = carriage.distance
            wait(200)
            compare(carriage.distance, at)
        }

        // The tests draw without Vulkan.
        function test_without_vulkan_the_drawn_carriage_stays() {
            var m = ride()
            verify(find(m, "carriage").visible)
            compare(find(m, "stage").item, null)
            verify(!find(m, "ride").riding)
        }

        function test_without_a_song_the_ride_goes_and_the_next_begins_anew() {
            var m = ride()
            var view = find(m, "ride")
            view.stageFile = Qt.resolvedUrl("FakeRide.qml")
            view.vulkan = true
            var loader = find(m, "stage")
            tryVerify(function () { return loader.item !== null })
            loader.item.objectName = "first"

            m.app.queue = queueOf([], 0)
            m.app.status = "{}"
            tryCompare(loader, "item", null)

            m.app.queue = queueOf([1, 2], 1)
            m.app.status = status()
            tryVerify(function () { return loader.item !== null })
            compare(loader.item.objectName, "")
        }

        function test_the_ride_is_told_the_frame_rate() {
            var m = ride()
            var view = find(m, "ride")
            compare(view.rate, 60)
            m.app.settings = JSON.stringify({ "frame-rate": "screen" })
            compare(view.rate, 0)
        }

        function test_the_ride_is_told_the_queue() {
            var m = ride()
            m.app.catalog = catalog(2)
            m.app.end("catalog", "ok", "")
            var view = find(m, "ride")
            var stops = JSON.parse(view.stops)
            compare(stops.map(function (s) { return s.key }).join(), "1,2,3,4,5,6")
            compare(stops[0].title, "Title 1")
            compare(stops[0].energy, 0.5)
            verify(stops[5].energy === undefined)
            var line = JSON.parse(view.line)
            compare(line.current, 3)
            compare(line.left, 150)
            compare(line.again, false)
            compare(line.bpm, 100)
            verify(view.running)

            var broken = JSON.parse(m.app.queue)
            broken.entries[3].broken = true
            m.app.queue = JSON.stringify(broken)
            compare(JSON.parse(view.stops).map(function (s) { return s.key }).join(), "1,2,3,5,6")
        }

        // 150 s of the song left: 75 at double speed.
        function test_the_ride_counts_the_tempo() {
            var m = ride()
            var view = find(m, "ride")
            var paced = JSON.parse(status())
            paced.tempo = 200
            m.app.status = JSON.stringify(paced)
            compare(JSON.parse(view.line).left, 75)
        }

        function test_the_ride_hears_repeat_one_and_pause() {
            var m = ride()
            var view = find(m, "ride")
            var again = JSON.parse(status())
            again.repeat = "one"
            m.app.status = JSON.stringify(again)
            compare(JSON.parse(view.line).again, true)
            m.app.status = status(true)
            verify(!view.running)
        }

        function test_nothing_queued_no_train() {
            var m = open("Linie")
            verify(says(m.page, m.page.t("Kein Zug unterwegs", "No train running")))
            verify(!find(m, "platform").visible)
            // Without a song there is no world outside.
            verify(!find(m, "stage").visible)
        }

        function test_the_platform_takes_a_queue_up() {
            var one = { id: 4, kind: "album", count: null, named: { album: "Night Line" }, song: song(9), position: 62 }
            var m = open("Linie", { begun: JSON.stringify([one]) })
            m.page.width = root.width
            m.page.height = root.height
            var card = find(m, "platformCard")
            waitForRendering(m.page)
            mouseClick(card)
            compare(m.app.calls[m.app.calls.length - 1].kind, "takeUp")
        }

        function test_narrow_the_line_stands_upright() {
            var m = ride(460, 760)
            verify(!findChild(m.page, "map") || !find(m, "map").visible)
            verify(find(m, "rows").visible)
            verify(find(m, "earlier").visible)
            compare(find(m, "label4").text, "Title 4")
            mouseClick(find(m, "grip4"))
            compare(said(m.app), "jump 4")
            mouseClick(find(m, "earlier"))
            compare(said(m.app), "jump 4; queueRemove 6")
        }

        function test_the_mode_never_sets_a_scene() {
            var m = ride()
            mouseClick(find(m, "grip5"))
            pull(m, "grip5", 0, 180)()
            keyClick(Qt.Key_Minus)
            compare(m.app.count("scene"), 0)
            compare(m.app.count("playList"), 0)
        }

        // 150 s of the song left: 75 at double speed.
        function test_the_times_count_the_tempo() {
            var m = ride()
            m.app.status = JSON.stringify({ song: song(3), position: 50, length: 200, paused: false, tempo: 200 })
            compare(find(m, "label4").text, "03:01 Title 4")
            compare(find(m, "signIn").text, m.page.t("in 1:15", "in 1:15"))
        }
    }
}
