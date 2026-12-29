import QtQuick
import QtTest
import Kante

// The third face of the cover in "Jetzt": a display or one of klang's own visualizers, in the
// cover's square, chosen by the name in its corner.
Item {
    id: root
    width: 460
    height: 800

    TestCase {
        name: "Visuals"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../NowTab.qml"))
        property Component playerMaker: Qt.createComponent(Qt.resolvedUrl("../PlayerPage.qml"))
        property Component viewMaker: Qt.createComponent(Qt.resolvedUrl("../DisplayView.qml"))
        property Component spyMaker: Component { SignalSpy {} }
        property Component windowMaker: Component {
            QtObject {
                property var modes: []
                property string uiDisplay: "wave"
                property string uiVisual: "prism"
            }
        }

        readonly property var own: ["night", "mountains", "prism", "clock"]
        // Milkdrop is offered with them; it is tested in tst_milkdrop.qml.
        readonly property var all: own.concat(["milkdrop", "wave", "spectrum", "spectrogram", "loudness", "vu", "oscilloscope", "stereo"])

        function onAir() {
            return JSON.stringify({ song: null, position: 5, length: null, paused: false,
                onAir: { id: "r", name: "Funk", cover: null, homePage: null, state: "playing", title: "Ada - Eins",
                         song: null, why: "" } })
        }

        // A station has sound and no song: what needs only the sound runs there.
        function test_a_station_has_the_visualizers_of_the_sound_data() {
            return [
                { tag: "night", chosen: "night", shows: "night" },
                { tag: "spectrum", chosen: "spectrum", shows: "spectrum" },
                { tag: "stereo", chosen: "stereo", shows: "stereo" },
                { tag: "the waveform needs a song", chosen: "wave", shows: "night" },
                { tag: "the bar clock needs a song", chosen: "clock", shows: "night" }
            ]
        }
        function test_a_station_has_the_visualizers_of_the_sound(data) {
            var o = open({ visual: data.chosen })
            o.app.status = onAir()
            var turn = find(o.page, "read")
            verify(turn.enabled)
            mouseClick(turn)
            var view = find(o.page, data.shows + "Display")
            verify(view.live === undefined || view.live)
            compare(o.app.count("grid"), 0)
            mouseClick(find(o.page, "visualName"))
            var choice = find(o.page, "visualChoice")
            compare(choice.offered.indexOf("wave"), -1)
            compare(choice.offered.indexOf("clock"), -1)
            verify(choice.offered.indexOf("oscilloscope") >= 0)
        }

        function cleanup() {
            KanteStyle.motion = true
        }

        function status(paused) {
            var song = { id: "a", title: "Title", artist: "Artist", album: "Album", duration: 200, cover: "al" }
            return JSON.stringify({ song: song, position: 50, length: 200, paused: paused === true })
        }

        function spectrum(value) {
            var out = []
            for (var i = 0; i < 32; i++) {
                out.push(value)
            }
            return JSON.stringify(out)
        }

        function fake() {
            var app = createTemporaryObject(fakeMaker, root, { status: status(), level: 0.3, low: 0.3, spectrum: spectrum(0.6) })
            verify(app, fakeMaker.errorString())
            return app
        }

        function open(props) {
            var app = fake()
            var page = createTemporaryObject(maker, root, Object.assign({ app: app, width: root.width, height: root.height }, props || {}))
            verify(page, maker.errorString())
            waitForRendering(page)
            return { app: app, page: page }
        }

        // The page with its cover turned to the display.
        function shown(visual) {
            var o = open({ visual: visual, face: 2 })
            o.view = find(o.page, visual + "Display")
            return o
        }

        function find(page, name) {
            var item = findChild(page, name)
            verify(item, name)
            return item
        }

        // A thing that is new on the page: with its size.
        function laid(page, name) {
            var item = find(page, name)
            tryVerify(function () { return item.height > 0 }, 1000, name)
            return item
        }

        function inPopup(page, name) {
            return find(find(page, "visualChoice").contentItem, name)
        }

        function choose(page) {
            var popup = find(page, "visualChoice")
            mouseClick(find(page, "visualName"))
            tryCompare(popup, "opened", true)
            return popup
        }

        function face(page) {
            if (findChild(page, "cover").visible) {
                return "cover"
            }
            if (findChild(page, "visual")) {
                return "display"
            }
            return findChild(page, "lyrics") ? "lyrics" : "?"
        }

        function test_the_button_turns_the_cover_to_words_display_and_back() {
            var o = open()
            compare(face(o.page), "cover")
            var faces = ["lyrics", "display", "cover"]
            for (var i = 0; i < faces.length; i++) {
                mouseClick(find(o.page, "read"))
                tryVerify(function () { return face(o.page) === faces[i] }, 1000, faces[i])
            }
            mouseClick(find(o.page, "read"))
            mouseClick(find(o.page, "read"))
            var square = laid(o.page, "visual")
            compare(square.width, square.height)
        }

        // A timed line still takes its tap: it seeks.
        function test_a_timed_line_seeks() {
            var p = open({ face: 1 })
            p.app.lyrics = JSON.stringify({ id: "a", lines: [{ at: 1, text: "one" }] })
            p.app.end("lyrics", "ok")
            var words = laid(p.page, "lyrics")
            var list = findChild(words, "lines")
            tryVerify(function () { return list.contentHeight > 0 })
            mouseClick(list, list.width / 2, list.contentHeight / 2)
            compare(p.app.calls[p.app.calls.length - 1].kind, "seek")
            compare(face(p.page), "lyrics")
        }

        // A short window over a long queue: turning must not move the list.
        function test_turning_keeps_the_square_where_it_is() {
            var o = open({ height: 500 })
            var entries = ["a", "b", "c", "d", "e", "f", "g", "h"].map(function (id, i) {
                return { key: i + 1, broken: false, song: { id: id, title: id, artist: "x", duration: 100 } }
            })
            o.app.queue = JSON.stringify({ playing: 1, waits: null, entries: entries })
            waitForRendering(o.page)
            o.page.home()
            wait(50)
            var list = find(o.page, "coming")
            var top = function (name) { return find(o.page, name).mapToItem(list, 0, 0).y }
            var at = top("cover")
            var names = ["lyrics", "visual", "cover", "lyrics"]
            for (var i = 0; i < names.length; i++) {
                mouseClick(find(o.page, "read"))
                tryVerify(function () { var item = findChild(o.page, names[i]); return item && item.visible && item.height > 0 }, 1000, names[i])
                wait(50)
                compare(top(names[i]), at, names[i])
            }
        }

        // The waveform under the cover, in it and in the popup: one song, one download.
        function test_the_wave_is_asked_for_once() {
            var o = open({ face: 2, visual: "wave" })
            verify(find(o.page, "visual"))
            choose(o.page)
            compare(o.app.calls.filter(function (c) { return c.kind === "wave" }).length, 1)
        }

        // The card grows by the waveform: at the top it stays at the top.
        function test_a_late_wave_leaves_the_cover_in_sight() {
            var o = open({ height: 500 })
            var entries = ["a", "b", "c", "d", "e", "f", "g", "h"].map(function (id, i) {
                return { key: i + 1, broken: false, song: { id: id, title: id, artist: "x", duration: 100 } }
            })
            o.app.queue = JSON.stringify({ playing: 1, waits: null, entries: entries })
            waitForRendering(o.page)
            o.page.home()
            wait(50)
            var list = find(o.page, "coming")
            var top = function () { return find(o.page, "cover").mapToItem(list, 0, 0).y }
            var at = top()
            o.app.wave = JSON.stringify({ id: "a", points: [0.5, 1] })
            o.app.end("wave", "ok")
            wait(100)
            compare(top(), at)
        }

        // No waveform, no empty square: it says why.
        function test_the_cover_says_why_there_is_no_wave() {
            var o = open({ face: 2, visual: "wave" })
            var said = function () { var note = findChild(o.page, "waveNote"); return note && note.visible ? note.text : "" }
            compare(said(), o.page.t("Wellenform lädt …", "Loading the waveform …"))
            o.app.end("wave", "failed", "broken file")
            verify(said().indexOf("broken file") >= 0, said())
            o.app.status = JSON.stringify({ song: null })
            o.page.face = 0
            o.page.face = 2
            o.app.status = status()
            o.app.wave = JSON.stringify({ id: "a", points: [0.5, 1] })
            o.app.end("wave", "ok")
            compare(said(), "")
        }

        // It failed before the cover was turned: known all the same.
        function test_a_wave_that_failed_before_is_told() {
            var o = open({ visual: "wave" })
            o.app.end("wave", "failed", "broken file")
            o.page.face = 2
            verify(find(o.page, "waveNote").text.indexOf("broken file") >= 0)
        }

        // The song before failed; this one's is on its way.
        function test_an_old_failure_is_not_this_song_s() {
            var o = open({ visual: "wave" })
            o.page.display = "spectrum"
            var next = JSON.parse(o.app.status)
            next.song.id = "b"
            o.app.status = JSON.stringify(next)
            o.app.end("wave", "failed", "broken file")
            o.page.face = 2
            var note = find(o.page, "waveNote")
            compare(note.text, o.page.t("Wellenform lädt …", "Loading the waveform …"))

            // Failed itself, and turned to once more: it is asked for again.
            o.app.end("wave", "failed", "broken file")
            verify(note.text.indexOf("broken file") >= 0)
            o.page.face = 0
            o.page.face = 2
            compare(find(o.page, "waveNote").text, o.page.t("Wellenform lädt …", "Loading the waveform …"))
        }

        // The card's waveform loaded for both and goes: the cover's asks itself.
        function test_the_cover_goes_on_alone() {
            var o = open({ face: 2, visual: "wave" })
            o.page.display = "vu"
            compare(o.app.calls.filter(function (c) { return c.kind === "wave" }).length, 2)
        }

        function test_the_popup_below_asks_for_no_second_wave() {
            var o = open({ face: 2, visual: "wave", display: "spectrum" })
            mouseClick(find(o.page, "displayName"))
            tryVerify(function () { return findChild(o.page, "displayChoice").opened })
            compare(o.app.calls.filter(function (c) { return c.kind === "wave" }).length, 1)
        }

        function test_scrolled_away_it_rests() {
            var o = open({ face: 2, height: 500 })
            var entries = []
            for (var i = 0; i < 40; i++) {
                entries.push({ key: i + 1, broken: false, song: { id: "s" + i, title: "s" + i, artist: "x", duration: 100 } })
            }
            o.app.queue = JSON.stringify({ playing: 1, waits: null, entries: entries })
            waitForRendering(o.page)
            var view = find(o.page, "nightDisplay")
            tryVerify(function () { return view.running })
            find(o.page, "coming").positionViewAtEnd()
            tryVerify(function () { return !view.running })
            find(o.page, "coming").positionViewAtBeginning()
            tryVerify(function () { return view.running })
        }

        function test_the_button_turns_it_by_keys() {
            var o = open()
            var button = find(o.page, "read")
            var faces = ["lyrics", "display", "cover"]
            for (var i = 0; i < faces.length; i++) {
                verify(button.text !== "")
                button.forceActiveFocus()
                keyClick(Qt.Key_Space)
                tryVerify(function () { return face(o.page) === faces[i] }, 1000, faces[i])
            }
        }

        function test_the_first_visualizer_is_the_default() {
            var o = open({ face: 2 })
            compare(o.page.visual, "night")
            verify(find(o.page, "nightDisplay").running)
            var name = find(o.page, "visualName")
            verify(name.text === "Nachtstadt" || name.text === "Night city", name.text)
            verify(name.Accessible.name.indexOf(name.text) >= 0, name.Accessible.name)
        }

        function test_an_unknown_name_is_the_first_visualizer() {
            verify(find(open({ face: 2, visual: "fireworks" }).page, "nightDisplay"))
        }

        function test_only_the_shown_one_is_built_until_all_are_shown() {
            var o = open({ visual: "prism" })
            for (var i = 0; i < own.length; i++) {
                compare(findChild(o.page, own[i] + "Display"), null, own[i])
            }
            o.page.face = 2
            verify(find(o.page, "prismDisplay").running)
            compare(findChild(o.page, "nightDisplay"), null)
            compare(findChild(o.page, "mountainsDisplay"), null)

            var popup = choose(o.page)
            for (var j = 0; j < all.length; j++) {
                var cell = inPopup(o.page, "choose_" + all[j])
                compare(cell.chosen, all[j] === "prism", all[j])
                var preview = inPopup(o.page, "preview_" + all[j])
                if (all[j] !== "wave" && all[j] !== "milkdrop") {
                    var shows = find(preview, all[j] + "Display")
                    verify(shows.posed, all[j])
                    compare(shows.running, all[j] === "prism", all[j])
                }
            }
            popup.close()
            tryVerify(function () { return findChild(popup.contentItem, "nightDisplay") === null })
            o.page.face = 0
            tryVerify(function () { return findChild(o.page, "prismDisplay") === null })
        }

        function test_the_popup_stays_in_the_window() {
            var o = shown("night")
            var popup = choose(o.page)
            var item = popup.contentItem
            var last = inPopup(o.page, "choose_" + all[all.length - 1])
            var end = last.mapToItem(null, last.width, last.height)
            verify(end.x <= root.width, end.x)
            verify(end.y <= root.height, end.y)
        }

        function test_choosing_by_mouse_and_keys() {
            var o = shown("night")
            var told = createTemporaryObject(spyMaker, root, { target: o.page, signalName: "visualPicked" })
            var popup = choose(o.page)
            mouseClick(inPopup(o.page, "choose_mountains"))
            compare(told.count, 1)
            compare(told.signalArguments[0][0], "mountains")
            tryCompare(popup, "visible", false)
            compare(face(o.page), "display")

            wait(Qt.styleHints.mouseDoubleClickInterval + 50)
            var name = find(o.page, "visualName")
            name.forceActiveFocus()
            keyClick(Qt.Key_Return)
            tryCompare(popup, "opened", true)
            tryCompare(inPopup(o.page, "choose_night"), "activeFocus", true)
            keyClick(Qt.Key_Right)
            keyClick(Qt.Key_Down)
            verify(inPopup(o.page, "choose_milkdrop").activeFocus)
            keyClick(Qt.Key_Return)
            tryCompare(told, "count", 2)
            compare(told.signalArguments[1][0], "milkdrop")
        }

        function test_the_window_keeps_the_choice() {
            var app = fake()
            var window = createTemporaryObject(windowMaker, root)
            var player = createTemporaryObject(playerMaker, root, { app: app, window: window, width: root.width, height: root.height })
            verify(player, playerMaker.errorString())
            waitForRendering(player)
            var now = find(player, "now")
            compare(now.visual, "prism")
            now.visualPicked("mountains")
            compare(window.uiVisual, "mountains")
            compare(now.visual, "mountains")
        }

        // The waveform in the square still goes where it is clicked.
        function test_the_waveform_in_the_cover_seeks() {
            var o = open({ face: 2, visual: "wave" })
            o.app.wave = JSON.stringify({ id: "a", points: [0.5, 1, 0.5] })
            o.app.end("wave", "ok")
            var square = find(o.page, "visual")
            var wave = find(square, "wave")
            verify(wave.height > square.height / 2, wave.height)
            mouseClick(wave, wave.width / 2, wave.height / 2)
            compare(o.app.count("seek"), 1)
            compare(face(o.page), "display")
        }

        function test_pause_stops_each() {
            for (var i = 0; i < own.length; i++) {
                var o = shown(own[i])
                tryVerify(function () { return o.view.steps > 2 }, 3000, own[i])
                o.app.status = status(true)
                // It comes to rest, then no frame is drawn.
                tryVerify(function () { return !o.view.running }, 3000, own[i])
                var steps = o.view.steps
                o.app.spectrum = spectrum(1)
                o.app.beats += 1
                wait(250)
                compare(o.view.steps, steps, own[i])
            }
        }

        // A visualizer alone, stepped by hand: nothing but the calls count.
        function lone(name, size) {
            var app = fake()
            var view = createTemporaryObject(viewMaker, root, { app: app, name: name, width: size || 300, height: size || 300 })
            verify(view, viewMaker.errorString())
            verify(view.item, name)
            return { app: app, view: view.item }
        }

        function steps(o, n) {
            for (var i = 0; i < n; i++) {
                o.view.advance(0.033)
            }
        }

        function test_the_houses_rise_with_their_pitch_and_fall_slowly() {
            var o = lone("night")
            steps(o, 30)
            var up = o.view.heights[0]
            verify(up > 0.5, up)
            o.app.spectrum = spectrum(0)
            steps(o, 1)
            verify(o.view.heights[0] > up * 0.8, o.view.heights[0])
            steps(o, 150)
            verify(o.view.heights[0] < 0.1, o.view.heights[0])
        }

        function test_the_tram_keeps_the_beat_and_calm_has_none() {
            var o = lone("night")
            o.app.level = 0
            steps(o, 2)
            var at = o.view.tramAt
            o.app.beats += 1
            steps(o, 15)
            verify(o.view.tramAt > at, o.view.tramAt)
            verify(o.view.tramShown)
            KanteStyle.motion = false
            verify(o.view.calm)
            verify(!o.view.tramShown)
        }

        function test_the_ridges_run_back_newest_in_front() {
            var o = lone("mountains")
            o.app.spectrum = spectrum(0.2)
            steps(o, 120)
            o.app.spectrum = spectrum(1)
            steps(o, 8)
            var rows = o.view.ridges
            verify(rows.length > 10, rows.length)
            var peak = function (row) { return Math.max.apply(null, row.points) }
            verify(peak(rows[0]) > 2 * peak(rows[rows.length - 1]), peak(rows[0]))
        }

        function test_the_prism_turns_with_each_beat_and_calm_stands() {
            var o = lone("prism")
            o.app.level = 0
            steps(o, 2)
            var at = o.view.angles[0]
            o.app.beats += 1
            steps(o, 30)
            verify(o.view.angles[0] - at > 8, o.view.angles[0] - at)

            KanteStyle.motion = false
            at = o.view.angles[0]
            o.app.beats += 1
            steps(o, 30)
            compare(o.view.angles[0], at)
        }

        // Without beats it follows the sound: it turns while there is some, and only then.
        function test_without_beats_the_prism_follows_the_sound() {
            var o = lone("prism")
            var at = o.view.angles[0]
            steps(o, 60)
            verify(o.view.angles[0] > at)
            o.app.level = 0
            o.app.low = 0
            steps(o, 200)
            at = o.view.angles[0]
            steps(o, 30)
            fuzzyCompare(o.view.angles[0], at, 0.1)
        }

        function test_each_draws_small_and_large() {
            for (var i = 0; i < own.length; i++) {
                var sizes = [120, 600]
                for (var s = 0; s < sizes.length; s++) {
                    failOnWarning(/.?/)
                    var o = lone(own[i], sizes[s])
                    steps(o, 3)
                    o.app.beats += 1
                    steps(o, 3)
                    compare(o.view.steps, 6, own[i])
                    wait(50)
                }
            }
        }
    }
}
