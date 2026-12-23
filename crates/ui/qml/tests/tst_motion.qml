import QtQuick
import QtTest
import Kante

// Even motion of the displays: reports come late and in clumps, frames come at any pace.
Item {
    id: root
    width: 460
    height: 800

    TestCase {
        name: "Motion"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../NowTab.qml"))
        property Component viewMaker: Qt.createComponent(Qt.resolvedUrl("../DisplayView.qml"))

        readonly property var drawn: ["spectrum", "spectrogram", "loudness", "vu", "night", "mountains", "prism", "clock"]
        // Between two reports, in ms: in clumps, then late.
        readonly property var gaps: [0, 33, 0, 100, 66, 0, 33, 100, 33, 0, 66]

        function cleanup() {
            KanteStyle.motion = true
        }

        function spectrum(value) {
            var out = []
            for (var i = 0; i < 32; i++) {
                out.push(value)
            }
            return JSON.stringify(out)
        }

        function status(paused) {
            var song = { id: "a", title: "Title", artist: "Artist", album: "Album", duration: 200, cover: "al" }
            return JSON.stringify({ song: song, position: 50, length: 200, paused: paused === true })
        }

        function fake() {
            var app = createTemporaryObject(fakeMaker, root, { status: status(), spectrum: spectrum(0) })
            verify(app, fakeMaker.errorString())
            return app
        }

        function lone(name, props) {
            var app = fake()
            var view = createTemporaryObject(viewMaker, root,
                Object.assign({ app: app, name: name, width: 300, height: 300, songId: "a", length: 200 }, props || {}))
            verify(view, viewMaker.errorString())
            verify(view.item, name)
            return { app: app, view: view.item, host: view }
        }

        // Feeds reports in clumps for `seconds`, frames of `frame` s; returns what `value` gave
        // after each frame.
        function play(o, frame, seconds, value) {
            var out = [value()]
            var time = 0
            var next = 0
            var report = 0
            while (time < seconds) {
                time += frame
                while (next <= time) {
                    // Loud and quiet by turns, a beat with every third report.
                    var loud = report % 4 < 2 ? 0.9 : 0.1
                    o.app.spectrum = spectrum(loud)
                    o.app.level = loud
                    o.app.low = loud
                    if (report % 3 === 0) {
                        o.app.beats += 1
                    }
                    next += gaps[report % gaps.length] / 1000
                    report++
                }
                o.view.advance(frame)
                out.push(value())
            }
            return out
        }

        // The largest step of `values` a frame, and the largest change of that step.
        function steps(values, wrap) {
            var most = 0
            var bend = 0
            var last = 0
            for (var i = 1; i < values.length; i++) {
                var step = values[i] - values[i - 1]
                if (wrap && step < -wrap / 2) {
                    step += wrap
                }
                most = Math.max(most, Math.abs(step))
                if (i > 1) {
                    bend = Math.max(bend, Math.abs(step - last))
                }
                last = step
            }
            return { most: most, bend: bend }
        }

        // `speed`: the most a second; the step grows with the frame time only. `turn`: the most
        // the speed may change in a second.
        function even(name, value, speed, turn, wrap) {
            var frames = [0.016, 0.007]
            for (var i = 0; i < frames.length; i++) {
                var o = lone(name)
                var values = play(o, frames[i], 4, function () { return value(o.view) })
                var got = steps(values, wrap)
                verify(got.most <= speed * frames[i], name + " at " + frames[i] + ": step " + got.most)
                verify(got.bend <= turn * frames[i] * frames[i], name + " at " + frames[i] + ": bend " + got.bend)
                var reach = Math.max.apply(null, values) - Math.min.apply(null, values)
                verify(reach > speed * 0.005, name + " does not move: " + reach)
            }
        }

        function test_the_bars_move_evenly() {
            even("spectrum", function (v) { return v.bars[3] }, 15, 1000)
            even("spectrum", function (v) { return v.peaks[3] }, 15, 1000)
        }

        function test_the_needle_moves_evenly() {
            even("vu", function (v) { return v.deflection }, 15, 800)
        }

        function test_the_tram_drives_evenly() {
            even("night", function (v) { return v.tramAt }, 0.4, 2, 1)
        }

        function test_the_houses_move_evenly() {
            even("night", function (v) { return v.heights[2] }, 15, 1000)
        }

        function test_the_prism_turns_evenly() {
            even("prism", function (v) { return v.angles[0] }, 300, 20000)
            even("prism", function (v) { return v.angles[7] }, 300, 5000)
        }

        function test_the_ridges_scroll_evenly() {
            even("mountains", function (v) { return v.travel }, 8, 1, 0)
        }

        function test_the_spectrogram_scrolls_by_fractions() {
            var o = lone("spectrogram")
            var values = play(o, 0.007, 2, function () { return o.view.travel })
            var got = steps(values)
            verify(got.most > 0 && got.most < 1, "columns a frame: " + got.most)
        }

        function test_the_loudness_scrolls_by_fractions() {
            var o = lone("loudness")
            var values = play(o, 0.007, 2, function () { return o.view.travel })
            var got = steps(values)
            verify(got.most > 0 && got.most < 1, "samples a frame: " + got.most)
        }

        // Reports of the place come every 100 ms, some late.
        function test_the_clock_runs_evenly() {
            var o = lone("clock", { live: true, position: 10 })
            var time = 0
            var values = [o.view.at]
            var due = 0
            var i = 0
            while (time < 6) {
                time += 0.016
                if (time >= due) {
                    o.host.position = 10 + time - (i % 5 === 0 ? 0.08 : 0)
                    due += (i++ % 7 === 0) ? 0.3 : 0.1
                }
                o.view.advance(0.016)
                values.push(o.view.at)
            }
            var got = steps(values)
            verify(got.most <= 1.5 * 0.016, "step " + got.most)
            verify(got.bend <= 3 * 0.016 * 0.016 * 4, "bend " + got.bend)
        }

        function canvases(item, found) {
            if (String(item).indexOf("Canvas") >= 0) {
                found.push(String(item))
            }
            var kids = item.children || []
            for (var i = 0; i < kids.length; i++) {
                canvases(kids[i], found)
            }
            return found
        }

        function test_nothing_is_painted_by_canvas() {
            for (var i = 0; i < drawn.length; i++) {
                var o = lone(drawn[i])
                compare(canvases(o.view, []).length, 0, drawn[i])
            }
        }

        // Paused it comes to rest and then no frame is drawn; hidden nothing runs at once.
        function test_paused_and_hidden_nothing_runs() {
            for (var i = 0; i < drawn.length; i++) {
                var o = lone(drawn[i], { live: true })
                tryVerify(function () { return o.view.running }, 1000, drawn[i])
                o.host.live = false
                tryVerify(function () { return !o.view.running }, 2000, drawn[i])
                var frames = o.view.steps
                wait(100)
                compare(o.view.steps, frames, drawn[i])

                o.host.live = true
                o.host.visible = false
                verify(!o.view.running, drawn[i])
                o.host.live = false
                o.host.visible = true
                verify(!o.view.running, drawn[i])
            }
        }

        function test_at_pause_bars_and_needle_go_down_softly() {
            var o = lone("spectrum", { live: true })
            o.app.spectrum = spectrum(0.8)
            tryVerify(function () { return o.view.bars[0] > 0.7 })
            o.host.live = false
            verify(o.view.bars[0] > 0.5, "at once: " + o.view.bars[0])
            tryVerify(function () { return o.view.bars[0] === 0 && o.view.peaks[0] === 0 }, 2000)
        }

        // A spectrum heard loud and then silent: its peak is in mid fall.
        function falling() {
            var o = lone("spectrum", { live: true })
            o.app.spectrum = spectrum(0.8)
            for (var i = 0; i < 60; i++) {
                o.view.advance(0.016)
            }
            o.app.spectrum = spectrum(0)
            return o
        }

        // A peak leaves from where it was pushed and gains speed up to its fall, never below the bar.
        function test_a_peak_falls() {
            var o = falling()
            var values = [o.view.peaks[0]]
            for (var i = 0; i < 120; i++) {
                o.view.advance(0.016)
                values.push(o.view.peaks[0])
                verify(o.view.peaks[0] >= o.view.bars[0], o.view.peaks[0] + " under " + o.view.bars[0])
                verify(values[i + 1] <= values[i], "rose at " + i)
            }
            var got = steps(values)
            verify(got.most <= 0.5 * 0.016 + 0.0001, "step " + got.most)
            compare(values[values.length - 1], 0)
        }

        function test_at_pause_the_peaks_come_down_softly() {
            var o = falling()
            for (var i = 0; i < 30; i++) {
                o.view.advance(0.016)
            }
            var values = [o.view.peaks[0]]
            verify(values[0] > 0.5, "not in mid fall: " + values[0])
            o.host.live = false
            while (o.view.running && values.length < 100) {
                o.view.animate(0.016)
                values.push(o.view.peaks[0])
                verify(values[values.length - 1] <= values[values.length - 2], "rose")
            }
            var got = steps(values)
            compare(values[values.length - 1], 0)
            verify(got.most <= 3 * 0.016, "step " + got.most)
            verify(values[values.length - 2] < 0.01, "dropped from " + values[values.length - 2])
        }

        function cells(page, choice) {
            var out = {}
            var names = ["night", "mountains", "prism", "clock", "wave", "spectrum", "spectrogram", "loudness", "vu"]
            for (var i = 0; i < names.length; i++) {
                var cell = findChild(choice.contentItem, "choose_" + names[i])
                verify(cell, names[i])
                var preview = findChild(cell, "preview_" + names[i])
                verify(preview.item, "built at once: " + names[i])
                out[names[i]] = { cell: cell, shown: preview.item.item }
            }
            return out
        }

        function running(all) {
            return Object.keys(all).filter(function (name) { return name !== "wave" && all[name].shown.running })
        }

        function test_only_the_pointed_or_focused_preview_runs() {
            var app = fake()
            var page = createTemporaryObject(maker, root, { app: app, width: root.width, height: root.height, face: 2 })
            waitForRendering(page)
            var choice = findChild(page, "visualChoice")
            mouseClick(findChild(page, "visualName"))
            var all = cells(page, choice)
            var size = [choice.width, choice.height, all.vu.cell.width, all.vu.cell.height]
            tryCompare(choice, "opened", true)
            compare([choice.width, choice.height, all.vu.cell.width, all.vu.cell.height], size)
            compare(running(all), ["night"])

            mouseMove(all.prism.cell, 5, 5)
            tryVerify(function () { return running(all).join() === "prism" }, 1000, running(all).join())
            mouseMove(root, root.width - 1, root.height - 1)
            tryVerify(function () { return running(all).join() === "night" }, 1000)

            keyClick(Qt.Key_Right)
            tryVerify(function () { return running(all).join() === "mountains" }, 1000)

            app.status = status(true)
            tryVerify(function () { return running(all).length === 0 }, 2000)
        }
    }
}
