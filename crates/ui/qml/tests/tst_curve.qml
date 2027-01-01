import QtQuick
import QtTest

// The headphones' curve on the card "Headphones": a profile from a file, and Undo.
Item {
    id: root
    width: 600
    height: 1600

    QtObject {
        id: fakeWindow
        function closeSettings() {}
        function quit() {}
    }

    TestCase {
        name: "HeadphoneCurve"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component pageMaker: Qt.createComponent(Qt.resolvedUrl("../SettingsPage.qml"))

        readonly property var one: [{ kind: "peak", hz: 1000, "gain-db": 0, q: 1 }]

        // Settings that keep what is set, as the service does.
        function make(curve) {
            var app = createTemporaryObject(fakeMaker, root)
            app.settings = JSON.stringify({ dsp: { hearing: "headphones", eq: { enabled: true, bands: one },
                                                   "headphone-curve": curve || { name: "", "preamp-db": 0, enabled: false, bands: [] } } })
            app.calls = []
            var page = createTemporaryObject(pageMaker, root, { app: app, window: fakeWindow, width: root.width, height: root.height })
            verify(page, pageMaker.errorString())
            var rows = findChild(page, "headphoneCurve")
            rows.soundSet.connect(function (device, changes) {
                var settings = JSON.parse(app.settings)
                for (var key in changes) {
                    var path = key.split(".")
                    var name = path.pop()
                    var at = path.reduce(function (node, part) { return node[part] }, settings)
                    at[name] = changes[key]
                }
                app.settings = JSON.stringify(settings)
            })
            waitForRendering(page)
            return { app: app, page: page, rows: rows }
        }
        function curve(t) { return JSON.parse(t.app.settings).dsp["headphone-curve"] }
        function equalizer(t) { return JSON.parse(t.app.settings).dsp.eq }

        readonly property var theirs: [{ kind: "low-shelf", hz: 90, "gain-db": 4, q: 0.7 },
                                            { kind: "peak", hz: 1500, "gain-db": -2.5, q: 1.4 }]

        // Without the limiter the curve is made up for only as far as there is room.
        function test_without_the_limiter_it_may_sound_quieter_and_says_so() {
            var t = make({ name: "Studio", "preamp-db": -6, enabled: true, bands: one })
            var row = findChild(t.page, "curveRow")
            verify(row.hint.indexOf("Limiter") < 0, row.hint)
            var settings = JSON.parse(t.app.settings)
            settings.dsp.limiter = { enabled: false }
            t.app.settings = JSON.stringify(settings)
            verify(row.hint.indexOf("Limiter") >= 0, row.hint)
        }

        function test_a_profile_becomes_the_curve_and_undo_brings_the_old_one_back() {
            var old = { name: "Old · Carla", "preamp-db": -1, enabled: false, bands: one }
            var t = make(old)
            t.app.profile = { preamp: -4.2, bands: theirs }
            t.rows.read("file:///tmp/My%20Phones/ParametricEQ.txt")
            compare(t.app.calls.filter(function (c) { return c.kind === "eqFile" })[0].args[0],
                    "/tmp/My Phones/ParametricEQ.txt")
            compare(curve(t), { name: "", "preamp-db": -4.2, enabled: true, bands: theirs })
            // The equalizer stays the person's own.
            compare(equalizer(t), { enabled: true, bands: one })
            verify(!findChild(t.page, "curveSaid").visible)

            findChild(t.page, "curveUndo").clicked()
            compare(curve(t), old)
            verify(!findChild(t.page, "curveUndo").visible)
        }

        function test_values_beyond_the_limits_are_limited_and_said() {
            var t = make()
            t.app.profile = { preamp: 40, bands: [{ kind: "peak", hz: 1000, "gain-db": 20, q: 1 }] }
            t.rows.read("file:///x")
            compare(curve(t).bands[0]["gain-db"], 12)
            compare(curve(t)["preamp-db"], 6)
            verify(findChild(t.page, "curveSaid").visible)
        }

        function test_a_limited_cut_lowers_the_preamp_of_a_file_too() {
            var t = make()
            var boost = { kind: "peak", hz: 1000, "gain-db": 10, q: 1 }
            t.app.profile = { preamp: -1, bands: [boost, boost, { kind: "peak", hz: 1000, "gain-db": -20, q: 1 }] }
            t.rows.read("file:///x")
            compare(curve(t)["preamp-db"], -9)
            var said = findChild(t.page, "curveSaid").text
            verify(said.indexOf("um 8 dB gesenkt") >= 0 || said.indexOf("by 8 dB") >= 0, said)
        }

        function test_a_preamp_that_cannot_go_low_enough_is_said() {
            var boost = { kind: "peak", hz: 1000, "gain-db": 10, q: 1 }
            var bands = [boost, boost, { kind: "peak", hz: 1000, "gain-db": -20, q: 1 }]
            var t = make()
            var said = findChild(t.page, "curveSaid")
            var enough = /damit nichts lauter|so nothing gets louder/
            var short_ = /trotzdem lauter|still louder/
            ;[-28, -30].forEach(function (preamp) {
                t.app.profile = { preamp: preamp, bands: bands }
                t.rows.read("file:///x")
                compare(curve(t)["preamp-db"], -30)
                verify(!enough.test(said.text) && short_.test(said.text), preamp + ": " + said.text)
            })
        }

        function test_a_file_that_is_none_changes_nothing_and_says_why() {
            var t = make()
            var said = findChild(t.page, "curveSaid")
            var faults = [["read", null], ["size", null], ["no-filters", null], ["too-many", 12],
                          ["kind", "BP"], ["line", 3]]
            var texts = faults.map(function (fault) {
                t.app.profile = { error: fault[0], detail: fault[1] }
                t.rows.read("file:///x")
                verify(said.visible, fault[0])
                return said.text
            })
            compare(new Set(texts).size, faults.length)
            verify(texts[3].indexOf("12") >= 0 && texts[4].indexOf("BP") >= 0 && texts[5].indexOf("3") >= 0, texts)
            compare(curve(t).bands, [])
            compare(t.app.calls.filter(function (c) { return c.kind === "setSound" }).length, 0)
        }

        function test_the_profile_button_is_reached_by_keyboard() {
            var t = make()
            var button = findChild(t.page, "curveFile")
            button.forceActiveFocus()
            verify(button.activeFocus)
            verify(button.text.length > 0)
        }
    }
}
