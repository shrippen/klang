import QtQuick
import QtTest
import Kante
import "../running.js" as Running

// The running waveform against the fake app: where the song stands under the head, the second
// lane of the next song, dragging, keys, wheel, and the change of songs.
Item {
    id: root
    width: 600
    height: 400

    TestCase {
        name: "RunningWave"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../RunningDisplay.qml"))

        // Twelve seconds across the 600 pixels: 50 pixels a second, the head at 200.
        readonly property real pixels: 50
        readonly property real head: 200

        function song(id) {
            return { id: id, title: "Title " + id, artist: "Artist", duration: 200 }
        }

        // The mix of a into b: from second 190 of a, b enters at 4 and both run at speed 1.
        function mix(from, to) {
            return { from: { id: from, title: "Title " + from }, to: { id: to, title: "Title " + to },
                     path: [[0, 190, 4], [8, 198, 12]] }
        }

        function status(id, position, extra) {
            var all = Object.assign({ song: song(id), position: position, length: 200, paused: true }, extra || {})
            return JSON.stringify(all)
        }

        // A wave of `seconds`, loud on every half second.
        function fine(id, seconds) {
            var low = ""
            for (var i = 0; i < seconds * 50; i++) {
                low += i % 25 < 4 ? "9" : "Q"
            }
            return JSON.stringify({ id: id, rate: 50, low: low, mid: low, high: low })
        }

        function grid(id, bars) {
            return JSON.stringify({ id: id, bpm: 120, bars: bars, loudness: bars.map(function () { return 1 }) })
        }

        function every2s(until) {
            var out = []
            for (var s = 0; s < until; s += 2) {
                out.push(s)
            }
            return out
        }

        function open(app, width) {
            var shown = createTemporaryObject(maker, root, { app: app, width: width || 600, live: false })
            verify(shown, maker.errorString())
            return shown
        }

        function fake(statusText) {
            var app = createTemporaryObject(fakeMaker, root, { status: statusText })
            verify(app, fakeMaker.errorString())
            return app
        }

        function calls(app, kind) {
            return app.calls.filter(function (c) { return c.kind === kind })
        }

        // What the service answers the waveform and the bars asked for last.
        function answer(app, id, seconds, bars) {
            app.waveFine = fine(id, seconds)
            app.end("waveFine", "ok")
            app.grid = grid(id, bars)
            app.end("grid", "ok")
        }

        function lane(shown, name) {
            var found = findChild(shown, name)
            verify(found, name)
            return found
        }

        // Where the second `s` of a lane's song is drawn, in the lane.
        function xOf(shown, laneItem, s) {
            var axis = Running.axisOf(laneItem.shape, s)
            return findChild(laneItem, "strip").x + axis * shown.pixels
        }

        function test_it_asks_for_the_song_and_shows_it_under_the_head() {
            var app = fake(status("a", 50))
            var shown = open(app)
            compare(calls(app, "waveFine").length, 1)
            compare(calls(app, "grid").length, 1)
            verify(findChild(shown, "flat").visible, "a flat line while it loads")

            answer(app, "a", 200, every2s(200))

            var upper = lane(shown, "upperLane")
            tryCompare(findChild(upper, "strip"), "x", head - 50 * pixels)
            compare(xOf(shown, upper, 50), head)
            verify(!findChild(shown, "flat").visible)
            compare(findChild(shown, "lowerLane"), null)
            verify(findChild(upper, "barLine"), "bar lines")
        }

        function test_without_bars_there_is_no_grid_and_an_arrow_jumps_five_seconds() {
            var app = fake(status("a", 50))
            var shown = open(app)
            answer(app, "a", 200, [])
            var upper = lane(shown, "upperLane")

            compare(findChild(upper, "barLine"), null)
            shown.forceActiveFocus()
            keyClick(Qt.Key_Right)

            compare(calls(app, "seek")[0].args[0], 55)
        }

        function test_the_arrows_jump_a_bar() {
            var app = fake(status("a", 51))
            var shown = open(app)
            answer(app, "a", 200, every2s(200))
            shown.forceActiveFocus()

            keyClick(Qt.Key_Right)
            compare(calls(app, "seek")[0].args[0], 52)
            app.status = status("a", 52)
            keyClick(Qt.Key_Left)
            compare(calls(app, "seek")[1].args[0], 50)
        }

        // Where the count slipped there is no bar line: none to jump to.
        function test_the_arrows_jump_no_line_where_the_count_slipped() {
            var app = fake(status("a", 51))
            var shown = open(app)
            app.waveFine = fine("a", 200)
            app.end("waveFine", "ok")
            var told = JSON.parse(grid("a", every2s(200)))
            told.unsure = [26, 27]
            app.grid = JSON.stringify(told)
            app.end("grid", "ok")
            shown.forceActiveFocus()

            keyClick(Qt.Key_Right)
            compare(calls(app, "seek")[0].args[0], 56)
        }

        // The song moves with the hand and only jumps on release; a tap jumps nowhere.
        function test_dragging_moves_the_song_and_jumps_on_release() {
            var app = fake(status("a", 50))
            var shown = open(app)
            answer(app, "a", 200, every2s(200))
            var scrub = lane(shown, "scrub")
            var upper = lane(shown, "upperLane")

            mouseClick(scrub, 300, 20)
            compare(calls(app, "seek").length, 0)

            mousePress(scrub, 300, 20)
            mouseMove(scrub, 200, 20)
            compare(calls(app, "seek").length, 0)
            fuzzyCompare(xOf(shown, upper, 50), head - 100, 1)
            mouseRelease(scrub, 200, 20)

            fuzzyCompare(calls(app, "seek")[0].args[0], 52, 0.05)
            fuzzyCompare(xOf(shown, upper, 52), head, 3)
        }

        function test_the_wheel_and_keys_change_the_span_within_its_bounds() {
            var app = fake(status("a", 50))
            var shown = open(app)
            answer(app, "a", 200, [])
            var scrub = lane(shown, "scrub")

            mouseWheel(scrub, 300, 20, 0, 120)
            fuzzyCompare(shown.span, Running.SPAN_S / 1.25, 0.01)
            for (var i = 0; i < 20; i++) {
                mouseWheel(scrub, 300, 20, 0, 120)
            }
            compare(shown.span, Running.LEAST_S)
            shown.forceActiveFocus()
            for (var k = 0; k < 20; k++) {
                keyClick(Qt.Key_Minus)
            }
            compare(shown.span, Running.MOST_S)
        }

        function test_narrow_it_still_has_its_head_at_a_third() {
            var app = fake(status("a", 50))
            var shown = open(app, 360)
            answer(app, "a", 200, every2s(200))

            var upper = lane(shown, "upperLane")

            compare(xOf(shown, upper, 50), 120)
            compare(shown.width, 360)
        }

        function test_the_next_song_lies_below_once_the_mix_is_in_sight() {
            var app = fake(status("a", 100, { next: { song: song("b"), mix: mix("a", "b") } }))
            var shown = open(app)
            answer(app, "a", 200, every2s(200))
            compare(findChild(shown, "lowerLane"), null, "the mix is far off")

            app.status = status("a", 185, { next: { song: song("b"), mix: mix("a", "b") } })
            var lower = lane(shown, "lowerLane")
            compare(calls(app, "waveFine").length, 2)
            answer(app, "b", 200, every2s(200))

            var upper = lane(shown, "upperLane")
            // b's second 4 is heard with a's 190: one under the other.
            compare(xOf(shown, lower, 4), xOf(shown, upper, 190))
            compare(xOf(shown, lower, 8), xOf(shown, upper, 194))
            var named = findChild(lower, "laneName")
            verify(named.visible && named.text.indexOf("Title b") >= 0, named.text)
        }

        // As the next song starts, it is the player's song, but nothing moves; it takes the
        // upper lane once the one before has left.
        function test_the_change_of_songs_does_not_jump() {
            var app = fake(status("a", 190, { next: { song: song("b"), mix: mix("a", "b") } }))
            var shown = open(app)
            answer(app, "a", 200, every2s(200))
            answer(app, "b", 200, every2s(200))
            var lower = lane(shown, "lowerLane")
            var at = xOf(shown, lower, 4)

            app.status = status("b", 4, { mixed: mix("a", "b") })

            compare(xOf(shown, lower, 4), at)
            compare(lane(shown, "lowerLane"), lower)
            compare(calls(app, "waveFine").length, 2, "nothing asked anew")

            // 30 seconds into b the mix has long left the display.
            app.status = status("b", 30, { mixed: mix("a", "b") })
            tryCompare(lower, "objectName", "upperLane")
            tryCompare(lower, "y", 0)
            compare(findChild(shown, "lowerLane"), null)
        }

        // Before the engine has said where the new song is, the player's 0 is not followed.
        function test_the_first_report_of_the_new_song_holds_the_mix() {
            var app = fake(status("a", 190, { next: { song: song("b"), mix: mix("a", "b") } }))
            var shown = open(app)
            answer(app, "a", 200, [])
            answer(app, "b", 200, [])

            app.status = status("b", 0, { mixed: mix("a", "b") })

            compare(xOf(shown, lane(shown, "lowerLane"), 4), head)
        }

        function test_it_glides_while_playing_and_stands_paused() {
            var app = fake(status("a", 50, { paused: false }))
            var shown = open(app)
            shown.live = true
            answer(app, "a", 200, [])
            var strip = findChild(lane(shown, "upperLane"), "strip")
            var at = strip.x

            tryVerify(function () { return strip.x < at - 5 }, 2000, "it runs")

            shown.live = false
            var stood = strip.x
            wait(150)
            compare(strip.x, stood)
        }

        function test_a_replaced_grid_is_asked_again() {
            var app = fake(status("a", 50))
            var shown = open(app)
            app.waveFine = fine("a", 200)
            app.end("waveFine", "ok")

            var mine = app.pending.grid
            app.loadGrid("other")
            app.loaded(mine, "grid", "replaced", "")
            wait(900)
            compare(calls(app, "grid").length, 2, "not while the other one loads")
            app.end("grid", "ok")

            compare(calls(app, "grid").length, 3)
            app.grid = grid("a", [0, 2])
            app.end("grid", "ok")
            tryVerify(function () { return shown.leadBars.length === 2 })
        }

        // Alone it has the whole height; with the next one each has half, and their bar lines
        // meet in one line.
        function test_alone_a_lane_is_full_and_shares_as_the_next_comes() {
            var app = fake(status("a", 100, { next: { song: song("b"), mix: mix("a", "b") } }))
            var shown = open(app)
            answer(app, "a", 200, every2s(200))
            var plot = lane(shown, "plot")
            var upper = lane(shown, "upperLane")
            compare(upper.height, plot.height)

            app.status = status("a", 185, { next: { song: song("b"), mix: mix("a", "b") } })
            answer(app, "b", 200, every2s(200))
            var lower = lane(shown, "lowerLane")
            tryCompare(upper, "height", plot.height / 2)
            tryCompare(lower, "y", plot.height / 2)

            var above = findChild(upper, "drawing")
            var below = findChild(lower, "drawing")
            compare(above.mapToItem(plot, 0, above.height).y, below.mapToItem(plot, 0, 0).y)
            compare(findChild(upper, "barLine").height, above.height)

            app.status = status("a", 100, { next: { song: song("b"), mix: mix("a", "b") } })
            tryCompare(upper, "height", plot.height)
        }

        function test_without_motion_the_lanes_move_at_once() {
            KanteStyle.motion = false
            var app = fake(status("a", 100, { next: { song: song("b"), mix: mix("a", "b") } }))
            var shown = open(app)
            answer(app, "a", 200, [])
            var upper = lane(shown, "upperLane")

            app.status = status("a", 185, { next: { song: song("b"), mix: mix("a", "b") } })

            var high = upper.height
            KanteStyle.motion = true
            compare(high, lane(shown, "plot").height / 2)
        }

        // A station has no song to run: as with the waveform only a flat line is left.
        function test_on_a_station_the_display_is_not_there() {
            var app = fake(status("a", 50))
            var shown = open(app)
            answer(app, "a", 200, every2s(200))
            var asked = app.calls.length

            app.status = JSON.stringify({ song: null, onAir: { id: "r", name: "Station" }, position: 0, paused: false })

            compare(findChild(shown, "upperLane"), null)
            verify(findChild(shown, "flat").visible)
            verify(!findChild(shown, "head").visible)
            verify(!findChild(shown, "scrub").enabled)
            verify(!shown.activeFocusOnTab)
            compare(app.calls.length, asked)
        }

        // The player reports ten times a second: what was heard before the jump is not followed.
        function test_after_a_jump_old_reports_do_not_take_it_back() {
            var app = fake(status("a", 51))
            var shown = open(app)
            answer(app, "a", 200, every2s(200))
            var upper = lane(shown, "upperLane")
            shown.forceActiveFocus()

            keyClick(Qt.Key_Right)
            app.status = status("a", 51.1)
            compare(xOf(shown, upper, 52), head)
            keyClick(Qt.Key_Right)
            compare(calls(app, "seek")[1].args[0], 54)

            wait(400)
            app.status = status("a", 54.05)
            compare(xOf(shown, upper, 54.05), head)
        }

        function test_sideways_rolls_nothing_and_small_turns_add_up() {
            var app = fake(status("a", 50))
            var shown = open(app)
            answer(app, "a", 200, [])
            var scrub = lane(shown, "scrub")

            mouseWheel(scrub, 300, 20, 120, 0)
            compare(shown.span, Running.SPAN_S)
            for (var i = 0; i < 7; i++) {
                mouseWheel(scrub, 300, 20, 0, 15)
            }
            compare(shown.span, Running.SPAN_S)
            mouseWheel(scrub, 300, 20, 0, 15)
            fuzzyCompare(shown.span, Running.SPAN_S / 1.25, 0.01)
        }

        property Component pageMaker: Component {
            Flickable {
                width: 600
                height: 300
                contentHeight: 900
            }
        }

        // The list brought the display under the pointer: the wheel stays the list's.
        function test_a_page_rolling_over_it_keeps_its_wheel() {
            var app = fake(status("a", 50))
            var page = createTemporaryObject(pageMaker, root)
            var shown = createTemporaryObject(maker, page.contentItem,
                { app: app, width: 600, live: false, within: page, y: 100 })
            verify(shown, maker.errorString())
            answer(app, "a", 200, [])
            waitForRendering(page)

            page.contentY = 40
            mouseWheel(page, 300, 90, 0, -120)

            compare(shown.span, Running.SPAN_S)
            verify(page.contentY > 40, page.contentY)
        }

        function test_unseen_it_asks_for_nothing() {
            var app = fake(status("a", 50))
            var shown = createTemporaryObject(maker, root,
                { app: app, width: 600, live: false, inSight: false })

            compare(app.calls.length, 0)
            shown.inSight = true
            compare(calls(app, "waveFine").length, 1)
            compare(calls(app, "grid").length, 1)
        }

        // The file may be longer than the server says.
        function test_it_ends_where_the_measured_song_does() {
            var app = fake(status("a", 199, { length: 200.9 }))
            var shown = open(app)
            answer(app, "a", 201, [])

            compare(lane(shown, "upperLane").shape.ends, 200.9)
            shown.jumpTo(300)
            fuzzyCompare(calls(app, "seek")[0].args[0], 200.4, 0.001)
        }

        // The service says "replaced" only once the old load is done itself: the newer one
        // may have been faster.
        function test_a_grid_replaced_after_the_other_came_is_asked_at_once() {
            var app = fake(status("a", 50))
            var shown = open(app)
            var mine = app.pending.grid

            app.loadGrid("other")
            app.end("grid", "ok")
            app.loaded(mine, "grid", "replaced", "")

            compare(calls(app, "grid").length, 3)
        }

        property Component clockMaker: Qt.createComponent(Qt.resolvedUrl("../DisplayView.qml"))

        function test_two_readers_of_the_grid_come_to_rest_data() {
            return [{ tag: "replaced first", late: false }, { tag: "replaced last", late: true }]
        }

        // The clock and the display ask for grids of the same window: as the service does
        // it, only the newest load is answered, the others are replaced.
        function test_two_readers_of_the_grid_come_to_rest(row) {
            var app = fake(status("a", 50))
            var shown = open(app)
            var view = createTemporaryObject(clockMaker, root,
                { app: app, name: "clock", width: 300, height: 300, songId: "b", position: 1, length: 200 })
            var ended = 0
            for (var round = 0; round < 10; round++) {
                var waiting = []
                var asked = 0
                app.calls.forEach(function (c, at) {
                    if (c.kind === "grid" && ++asked > ended) {
                        waiting.push({ id: c.args[0], request: at + 1 })
                    }
                })
                if (waiting.length === 0) {
                    break
                }
                ended += waiting.length
                var newest = waiting.pop()
                var replace = function (w) { app.loaded(w.request, "grid", "replaced", "") }
                if (!row.late) {
                    waiting.forEach(replace)
                }
                app.grid = grid(newest.id, [0, 2, 4])
                app.loaded(newest.request, "grid", "ok", "")
                if (row.late) {
                    waiting.forEach(replace)
                }
            }

            compare(shown.leadBars.length, 3)
            compare(view.item.gridded, true)
            verify(calls(app, "grid").length <= 4, calls(app, "grid").length)
        }

        function test_a_still_picture_asks_for_nothing() {
            var app = fake(status("a", 50))
            var shown = createTemporaryObject(maker, root,
                { app: app, width: 160, posed: true })
            verify(shown, maker.errorString())

            compare(app.calls.length, 0)
            verify(findChild(shown, "upperLane"))
        }

        function test_it_tells_a_screen_reader_where_it_is() {
            var app = fake(status("a", 65))
            var shown = open(app)
            answer(app, "a", 200, [])

            verify(shown.Accessible.description.indexOf("1:05") >= 0, shown.Accessible.description)
            verify(shown.Accessible.name.length > 0)
            verify(shown.activeFocusOnTab)
        }
    }
}
