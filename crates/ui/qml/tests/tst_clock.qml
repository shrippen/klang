import QtQuick
import QtTest
import Kante

// The bar clock: the song's bars as a ring, or its time without a grid.
Item {
    id: root
    width: 460
    height: 800

    TestCase {
        name: "Clock"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../NowTab.qml"))
        property Component viewMaker: Qt.createComponent(Qt.resolvedUrl("../DisplayView.qml"))

        function cleanup() {
            KanteStyle.motion = true
        }

        function status(id, position) {
            var song = { id: id, title: "Title", artist: "Artist", album: "Album", duration: 200, cover: "al" }
            return JSON.stringify({ song: song, position: position, length: 200, paused: false })
        }

        function fake() {
            var app = createTemporaryObject(fakeMaker, root, { status: status("a", 134), spectrum: "[]" })
            verify(app, fakeMaker.errorString())
            return app
        }

        // Bars of two seconds, 120 a minute.
        function grid(id) {
            var bars = []
            var loudness = []
            for (var i = 0; i < 100; i++) {
                bars.push(i * 2)
                loudness.push(i % 16 < 8 ? 0.5 : 1)
            }
            return JSON.stringify({ id: id, bpm: 120.4, bars: bars, loudness: loudness })
        }

        function lone(props) {
            var app = fake()
            var view = createTemporaryObject(viewMaker, root, Object.assign(
                { app: app, name: "clock", width: 300, height: 300, songId: "a", position: 134, length: 200 }, props || {}))
            verify(view, viewMaker.errorString())
            verify(view.item, "clock")
            return { app: app, view: view.item, host: view }
        }

        function text(o, name) {
            var item = findChild(o.view, name)
            verify(item, name)
            return item.visible ? item.text : ""
        }

        function answer(o, id) {
            o.app.grid = grid(id)
            o.app.end("grid", "ok")
        }

        function test_without_a_grid_it_shows_the_time() {
            var o = lone()
            compare(text(o, "clockBig"), "2:14")
            compare(text(o, "clockOver"), "")
            compare(o.view.gridded, false)
            // Unsure: an empty answer, no error text.
            o.app.grid = JSON.stringify({ id: "a", bpm: 0, bars: [], loudness: [] })
            o.app.end("grid", "empty")
            compare(text(o, "clockBig"), "2:14")
        }

        function test_with_a_grid_it_counts_the_bars_and_beats() {
            var o = lone()
            answer(o, "a")
            compare(o.view.gridded, true)
            compare(text(o, "clockBig"), "68")
            verify(["Takt", "Bar"].indexOf(text(o, "clockOver")) >= 0, text(o, "clockOver"))
            verify(text(o, "clockSmall").indexOf("100") >= 0, text(o, "clockSmall"))
            verify(text(o, "clockSmall").indexOf("120 BPM") >= 0, text(o, "clockSmall"))
            var beats = [134, 134.5, 135, 135.9].map(function (at) {
                o.host.position = at
                return o.view.beatOfBar
            })
            compare(beats, [1, 2, 3, 4])
        }

        // Lines where the count slipped are beats only: no beat of a bar there, and past the
        // first of them no number.
        function test_past_a_slip_no_bar_has_a_number() {
            var o = lone()
            var told = JSON.parse(grid("a"))
            told.unsure = [67, 68]
            o.app.grid = JSON.stringify(told)
            o.app.end("grid", "ok")
            o.host.position = 132
            compare(text(o, "clockBig"), "67")
            compare(o.view.beatOfBar, 1)
            o.host.position = 135
            compare(o.view.beatOfBar, 0)
            o.host.position = 140
            compare(o.view.beatOfBar, 1)
            compare(text(o, "clockBig"), "2:20")
            compare(text(o, "clockOver"), "")
            verify(text(o, "clockSmall").indexOf("100") < 0, text(o, "clockSmall"))
        }

        // The window hung for 0.45 s: the steps say less than the player.
        function test_after_a_hitch_the_beat_is_right_again() {
            var o = lone({ live: true })
            answer(o, "a")
            tryCompare(o.view, "running", true)
            o.host.position = 100
            o.host.position = 100.25
            for (var i = 1; i <= 30; i++) {
                o.view.advance(0.1)
                o.host.position = 100.25 + i * 0.1
            }
            verify(Math.abs(o.view.at - o.host.position) < 0.05, o.view.at + " for " + o.host.position)
        }

        // A little ahead of the player it waits for it: the bar just begun does not go back.
        function test_ahead_of_the_player_no_bar_goes_back() {
            var o = lone({ live: true })
            answer(o, "a")
            tryCompare(o.view, "running", true)
            o.host.position = 99.9
            o.view.at = 100.05
            for (var i = 1; i <= 40; i++) {
                var before = o.view.at
                o.host.position = 99.9 + i * 0.1
                verify(o.view.at >= before, o.view.at + " after " + before)
                o.view.advance(0.1)
            }
            verify(Math.abs(o.view.at - o.host.position) < 0.15, o.view.at + " for " + o.host.position)
        }

        // At double speed the song runs two seconds a second: the drawn time keeps up, evenly.
        function test_at_another_tempo_it_runs_with_the_song() {
            var o = lone({ live: true })
            o.app.status = JSON.stringify({ tempo: 200 })
            answer(o, "a")
            tryCompare(o.view, "running", true)
            o.host.position = 100
            for (var i = 1; i <= 40; i++) {
                var before = o.view.at
                o.view.advance(0.1)
                o.host.position = 100 + i * 0.2
                verify(o.view.at - before < 0.4, "a jump from " + before + " to " + o.view.at)
            }
            verify(Math.abs(o.view.at - o.host.position) < 0.1, o.view.at + " for " + o.host.position)
        }

        // A seek back is no lead to wait for.
        function test_after_a_seek_back_it_runs_at_full_pace() {
            var o = lone({ live: true })
            answer(o, "a")
            tryCompare(o.view, "running", true)
            o.host.position = 10
            compare(o.view.at, 10)
        }

        // Reduced motion: the mark goes to its bar, it does not glide.
        function test_calm_the_mark_goes_straight_to_its_bar() {
            KanteStyle.motion = false
            var o = lone({ live: true, position: 12 })
            answer(o, "a")
            tryCompare(o.view, "running", true)
            o.view.advance(0.016)
            compare(o.view.bar, 6)
            o.host.position = 14
            o.view.advance(0.016)
            compare(o.view.bar, 7)
            fuzzyCompare(o.view.mark, o.view.places.from[7] + o.view.places.width / 2, 0.0001)
        }

        // A still has run in already: pointed at, its ring stays.
        function test_a_still_clock_keeps_its_ring_when_it_starts() {
            var o = lone({ preview: true })
            compare(o.view.grown, 1)
            answer_without_ask(o)
            compare(o.view.gridded, true)
            compare(o.view.grown, 1)
            o.host.live = true
            compare(o.view.running, true)
            compare(o.view.grown, 1)
        }

        // A download may take a while: bars may still come.
        function test_it_says_that_it_counts_while_the_grid_loads() {
            var o = lone()
            var counting = text(o, "clockSmall")
            verify(["Takte werden\ngezählt …", "Counting\nthe bars …"].indexOf(counting) >= 0, counting)
            o.app.end("grid", "empty")
            verify(text(o, "clockSmall").indexOf("3:20") >= 0, text(o, "clockSmall"))
        }

        // The window has one grid: the running waveform loads the next song's into it.
        function test_another_songs_grid_takes_nothing_from_it() {
            var o = lone()
            answer(o, "a")
            answer(o, "b")
            compare(o.view.gridded, true)
            compare(text(o, "clockBig"), "68")
        }

        // Its load replaced by another one's, it asks again once that one is done.
        function test_a_grid_replaced_by_another_load_is_asked_again() {
            var o = lone()
            var mine = o.view.request
            o.app.loadGrid("b")
            o.app.loaded(mine, "grid", "replaced", "")
            compare(o.app.count("grid"), 2, "not while the other one loads")
            answer(o, "b")
            compare(o.app.count("grid"), 3)
            answer(o, "a")
            compare(o.view.gridded, true)
        }

        // "replaced" may come after the newer load's own end.
        function test_a_grid_replaced_after_the_other_came_is_asked_at_once() {
            var o = lone()
            var mine = o.view.request
            o.app.loadGrid("b")
            answer(o, "b")
            o.app.loaded(mine, "grid", "replaced", "")
            compare(o.app.count("grid"), 3)
        }

        function test_the_grid_of_another_song_is_not_drawn() {
            var o = lone()
            answer(o, "b")
            compare(o.view.gridded, false)
        }

        function test_it_asks_once_and_again_for_the_next_song() {
            var o = lone()
            compare(o.app.count("grid"), 1)
            o.host.position = 140
            answer(o, "a")
            compare(o.app.count("grid"), 1)
            o.host.songId = "b"
            compare(o.app.count("grid"), 2)
        }

        function test_unseen_it_asks_nothing() {
            var o = lone({ visible: false })
            compare(o.app.count("grid"), 0)
            o.host.visible = true
            compare(o.app.count("grid"), 1)
        }

        function test_a_preview_asks_nothing() {
            var o = lone({ preview: true })
            compare(o.app.count("grid"), 0)
            answer_without_ask(o)
            compare(o.view.gridded, true)
        }

        function answer_without_ask(o) {
            o.app.grid = grid("a")
        }

        function test_only_the_shown_clock_asks() {
            var app = fake()
            var page = createTemporaryObject(maker, root, { app: app, width: root.width, height: root.height, visual: "prism" })
            verify(page, maker.errorString())
            waitForRendering(page)
            page.face = 2
            var choice = findChild(page, "visualChoice")
            mouseClick(findChild(page, "visualName"))
            tryCompare(choice, "opened", true)
            tryVerify(function () { return findChild(choice.contentItem, "clockDisplay") !== null })
            compare(app.count("grid"), 0)
            mouseClick(findChild(choice.contentItem, "choose_clock"))
            page.visual = "clock"
            tryCompare(app.pending, "grid", app.lastId)
            compare(app.count("grid"), 1)
        }

        // Only the button under it turns the cover.
        function test_a_click_turns_nothing() {
            var app = fake()
            var page = createTemporaryObject(maker, root, { app: app, width: root.width, height: root.height, visual: "clock", face: 2 })
            waitForRendering(page)
            var square = findChild(page, "visual")
            tryVerify(function () { return square.height > 0 })
            mouseClick(square, square.width / 2, square.height / 2)
            wait(50)
            compare(page.face, 2)
            compare(app.count("seek"), 0)
        }

        function test_the_bass_pulses_it_unless_motion_is_reduced() {
            var o = lone()
            o.app.low = 1
            for (var i = 0; i < 20; i++) {
                o.view.advance(0.033)
            }
            verify(o.view.pulse > 0.5, o.view.pulse)
            KanteStyle.motion = false
            o.view.advance(0.033)
            compare(o.view.pulse, 0)
        }

        // Standing (no steps), a seek still shows.
        function test_at_pause_a_seek_shows() {
            var o = lone()
            answer(o, "a")
            o.host.position = 10
            compare(text(o, "clockBig"), "6")
        }

        function test_it_draws_small_and_large_with_and_without() {
            var sizes = [120, 600]
            for (var s = 0; s < sizes.length; s++) {
                failOnWarning(/.?/)
                var o = lone({ width: sizes[s], height: sizes[s] })
                o.view.advance(0.033)
                wait(50)
                answer(o, "a")
                o.view.advance(0.033)
                wait(50)
            }
        }
    }
}
