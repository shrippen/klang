import QtQuick
import QtTest
import "../scope.js" as Scope
import "../displays.js" as Displays

// The displays that draw the samples themselves: their maths, and that they ask for samples
// only while they draw.
Item {
    id: root
    width: 460
    height: 800

    TestCase {
        name: "Scope"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component viewMaker: Qt.createComponent(Qt.resolvedUrl("../DisplayView.qml"))

        // A sine of `period` frames starting at `phase`; right is left times `right`.
        function sine(period, phase, right) {
            var out = []
            for (var i = 0; i < Scope.FRAMES; i++) {
                var value = 0.5 * Scope.FULL * Math.sin(2 * Math.PI * i / period + phase)
                out.push(Math.round(value), Math.round(value * (right === undefined ? 1 : right)))
            }
            return out
        }
        function report(samples) {
            return JSON.stringify({ rate: 48000, samples: samples })
        }

        function open(name, props) {
            var app = createTemporaryObject(fakeMaker, root)
            verify(app, fakeMaker.errorString())
            var view = createTemporaryObject(viewMaker, root,
                Object.assign({ app: app, name: name, width: 300, height: 300, live: true }, props || {}))
            verify(view, viewMaker.errorString())
            waitForRendering(view)
            return { app: app, host: view, view: view.item }
        }

        function test_only_the_cover_has_the_stereo_field() {
            verify(Displays.NAMES.indexOf("oscilloscope") >= 0)
            compare(Displays.NAMES.indexOf("stereo"), -1)
            verify(Displays.COVER.indexOf("oscilloscope") >= 0)
            verify(Displays.COVER.indexOf("stereo") >= 0)
        }

        // Whatever the phase the report begins at, the picture begins at a rising zero.
        function test_the_trace_begins_at_a_rising_zero() {
            var phases = [0.5, 2, 3.5, 5]
            for (var i = 0; i < phases.length; i++) {
                var trace = Scope.trace(sine(100, phases[i]))
                compare(trace.length, Scope.SHOWN)
                verify(trace[0] >= 0 && trace[0] < 0.04, trace[0])
                verify(trace[1] > trace[0], trace[1])
            }
        }

        // A bass with an overtone rises through zero three times a round; report after report,
        // each a window (1024 frames) later, the picture stays the same.
        function test_a_bass_stands_still_data() {
            return [{ tag: "35 Hz", period: 1371 }, { tag: "60 Hz", period: 800 }, { tag: "110 Hz", period: 436 }]
        }
        function test_a_bass_stands_still(data) {
            var trace = []
            for (var n = 0; n < 12; n++) {
                var samples = []
                for (var i = 0; i < Scope.FRAMES; i++) {
                    var turn = 2 * Math.PI * (i + n * 1024) / data.period
                    var value = Math.round(Scope.FULL * (0.3 * Math.sin(turn) + 0.4 * Math.sin(3 * turn + 1)))
                    samples.push(value, value)
                }
                var next = Scope.trace(samples, trace)
                for (var k = 0; k < trace.length; k++) {
                    verify(Math.abs(next[k] - trace[k]) < 0.05, "report " + n + ": " + trace[k] + " became " + next[k])
                }
                trace = next
            }
        }

        // The picture is a number of frames: at a higher rate it is shorter.
        function test_the_marks_lie_within_the_picture_data() {
            return [{ tag: "44100" }, { tag: "48000" }, { tag: "96000" }, { tag: "192000" }]
        }
        function test_the_marks_lie_within_the_picture(data) {
            var t = open("oscilloscope")
            t.app.samples = JSON.stringify({ rate: Number(data.tag), samples: sine(100, 0) })
            tryCompare(t.view, "rate", Number(data.tag))
            var marks = t.view.marks
            verify(marks.length >= 3, marks.length + " marks")
            verify(marks[marks.length - 1] <= 0.85 * t.view.milliseconds, marks + " in " + t.view.milliseconds + " ms")
        }

        function test_without_a_crossing_it_begins_at_the_start() {
            var flat = sine(100, 0, 1).map(function () { return 1000 })
            compare(Scope.trigger(Scope.mids(flat), []), 0)
            compare(Scope.trace([]).length, 0)
        }

        function test_the_field_stands_upright_in_mono() {
            var mono = Scope.field([Scope.FULL, Scope.FULL], 1)[0]
            compare(mono.x, 0)
            compare(mono.y, 1)
            var left = Scope.field([Scope.FULL, 0], 1)[0]
            compare(left.x, -0.5)
            compare(left.y, 0.5)
            var against = Scope.field([Scope.FULL, -Scope.FULL], 1)[0]
            compare(against.x, -1)
            compare(against.y, 0)
        }

        function test_correlation() {
            fuzzyCompare(Scope.correlation(sine(100, 0, 1)), 1, 0.001)
            fuzzyCompare(Scope.correlation(sine(100, 0, -1)), -1, 0.001)
            compare(Scope.correlation(sine(100, 0, 0)), 0)
            compare(Scope.correlation([0, 0, 0, 0]), 0)
            var posed = Scope.correlation(Scope.posed())
            verify(posed > 0.2 && posed < 0.99, posed)
        }

        function test_the_oscilloscope_draws_what_is_heard_and_rests_at_pause() {
            var o = open("oscilloscope")
            compare(o.app.watchers, 1)
            o.app.samples = report(sine(100, 2))
            tryVerify(function () { return o.view.trace.length === Scope.SHOWN })
            verify(o.view.trace[1] > o.view.trace[0])
            fuzzyCompare(o.view.milliseconds, 8, 0.001)

            o.host.live = false
            tryVerify(function () { return !o.view.running }, 3000)
            compare(o.view.trace.length, 0)
            compare(o.app.watchers, 0)
            o.app.samples = report(sine(100, 1))
            wait(100)
            compare(o.view.trace.length, 0)
        }

        function test_the_stereo_field_tells_the_correlation() {
            var o = open("stereo")
            o.app.samples = report(sine(100, 0, 1))
            tryVerify(function () { return o.view.correlation > 0.95 }, 3000)
            o.app.samples = report(sine(100, 0, -1))
            tryVerify(function () { return o.view.correlation < -0.95 }, 3000)
            o.app.samples = report(sine(100, 0, 0))
            tryVerify(function () { return Math.abs(o.view.correlation) < 0.02 }, 3000)
        }

        function test_unseen_it_asks_for_nothing() {
            var names = ["oscilloscope", "stereo"]
            for (var i = 0; i < names.length; i++) {
                var o = open(names[i])
                compare(o.app.watchers, 1, names[i])
                o.host.visible = false
                compare(o.app.watchers, 0, names[i])
                o.host.visible = true
                compare(o.app.watchers, 1, names[i])
                o.view.inSight = false
                compare(o.app.watchers, 0, names[i])
            }
        }

        // Each asking has its end, also of a display that is thrown away while it draws.
        function test_every_display_lets_go_of_its_own() {
            var first = open("oscilloscope")
            var second = createTemporaryObject(viewMaker, root,
                { app: first.app, name: "stereo", width: 300, height: 300, live: true })
            verify(second)
            compare(first.app.watchers, 2)
            second.name = "vu"
            tryCompare(first.app, "watchers", 1)
            first.host.name = "vu"
            tryCompare(first.app, "watchers", 0)
        }

        // A still preview shows a made-up moment and asks for nothing until it runs.
        function test_a_preview_stands_still_without_asking() {
            var names = ["oscilloscope", "stereo"]
            for (var i = 0; i < names.length; i++) {
                var o = open(names[i], { live: false, preview: true })
                verify(o.view.posed, names[i])
                compare(o.app.watchers, 0, names[i])
                verify(!o.view.running, names[i])
                if (names[i] === "oscilloscope") {
                    compare(o.view.trace.length, Scope.SHOWN)
                } else {
                    verify(o.view.correlation > 0.2)
                }
                o.host.live = true
                compare(o.app.watchers, 1, names[i])
            }
        }
    }
}
