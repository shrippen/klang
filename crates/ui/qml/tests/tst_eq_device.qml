import QtQuick
import QtTest

// The equalizer per output device in the settings: the switch and the device it names.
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
        name: "EqDevice"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component pageMaker: Qt.createComponent(Qt.resolvedUrl("../SettingsPage.qml"))

        function make(status, settings) {
            var app = createTemporaryObject(fakeMaker, root)
            app.status = JSON.stringify(status)
            app.settings = JSON.stringify(settings || {})
            app.outputs = JSON.stringify([{ id: "alsa:front:CARD=Dac,DEV=0", name: "Example DAC" }])
            app.calls = []
            var page = createTemporaryObject(pageMaker, root, { app: app, window: fakeWindow, width: root.width, height: root.height })
            verify(page, pageMaker.errorString())
            waitForRendering(page)
            var toggle = findChild(page, "eqPerDevice")
            return { app: app, page: page, toggle: toggle, row: toggle.parent }
        }

        function hint(app, status) {
            app.status = JSON.stringify(status)
            var toggle = findChild(root, "eqPerDevice")
            return toggle.Accessible.description
        }

        function test_it_is_on_and_names_the_device_heard() {
            var t = make({ eqFor: { id: "sink:x:y", name: "Example Headset – Headphones" } })
            verify(t.toggle.checked)
            verify(t.toggle.Accessible.description.indexOf("Example Headset – Headphones") >= 0)
            verify(hint(t.app, { eqFor: { id: "alsa:front:CARD=Dac,DEV=0", name: null } }).indexOf("Example DAC") >= 0)
            var standard = hint(t.app, { eqFor: { id: "alsa:default", name: null } })
            verify(standard.indexOf("alsa:") < 0, standard)
        }

        readonly property var mine: [{ kind: "peak", hz: 1000, "gain-db": 0, q: 1 }]
        readonly property var theirs: [{ kind: "peak", hz: 200, "gain-db": 3, q: 1 },
                                       { kind: "peak", hz: 4000, "gain-db": -3, q: 1 }]

        function sound(device, bands, preamp) {
            return { "sound-of": { id: device }, dsp: { "preamp-db": preamp || 0, eq: { enabled: true, bands: bands } } }
        }
        // As the service does: settings and status name the new device.
        function switchTo(t, device, bands, preamp) {
            t.app.settings = JSON.stringify(sound(device, bands, preamp))
            t.app.status = JSON.stringify({ eqFor: { id: device, name: device } })
            t.app.calls = []
        }
        function writes(t) {
            return t.app.calls.filter(function (c) { return c.kind === "setSetting" || c.kind === "setSound" })
        }
        function sounds(t) {
            return t.app.calls.filter(function (c) { return c.kind === "setSound" })
                .map(function (c) { return { device: c.args[0], changes: JSON.parse(c.args[1]) } })
        }
        // The service has switched, the window is told with the answer to its next change.
        function switchUnnoticed(t, device, bands, preamp) {
            t.app.calls = []
            t.app.serve = function () {
                t.app.serve = null
                t.app.settings = JSON.stringify(sound(device, bands, preamp))
            }
        }
        // One write, naming `device`, with all of `keys`; `editor` shows the other's bands.
        function onePiece(t, device, keys) {
            var made = sounds(t)
            compare(writes(t).length, 1, JSON.stringify(t.app.calls))
            compare(made.length, 1)
            compare(made[0].device, device)
            compare(Object.keys(made[0].changes).sort(), keys)
        }
        function reveal(t, item) {
            var flick = t.page.flickable
            var y = item.mapToItem(flick.contentItem, 0, 0).y
            flick.contentY = Math.max(0, Math.min(y - 100, flick.contentHeight - flick.height))
        }

        // As many bands as before: the handle stays and keeps the pointer.
        function test_a_drag_ends_with_the_device_it_began_on() {
            var t = make({ eqFor: { id: "a", name: "a" } }, sound("a", mine))
            var editor = findChild(t.page, "eqEditor")
            var graph = findChild(t.page, "eqGraph")
            var dot = graph.handleAt(0)
            reveal(t, dot)
            var x = dot.width / 2, y = dot.height / 2
            var at = dot.mapToItem(graph, x, y)
            mousePress(graph, at.x, at.y)
            mouseMove(graph, at.x + 20, at.y - 10)

            var other = [theirs[0]]
            switchTo(t, "b", other)
            compare(editor.bands, other)
            mouseMove(graph, at.x + 60, at.y - 30)
            wait(250)
            mouseRelease(graph, at.x + 60, at.y - 30)
            compare(writes(t).length, 0, JSON.stringify(t.app.calls))
            compare(editor.bands, other)

            // Pressed anew, it moves again.
            var again = graph.handleAt(0)
            mousePress(again, x, y)
            mouseMove(graph, again.x + x + 20, again.y + y - 10)
            mouseRelease(graph, again.x + x + 20, again.y + y - 10)
            tryVerify(function () { return writes(t).length > 0 })
        }

        function test_a_held_key_stops_at_another_device() {
            var t = make({}, sound("a", mine))
            var graph = findChild(t.page, "eqGraph")
            var up = function (repeat) { return { key: Qt.Key_Up, modifiers: 0, isAutoRepeat: repeat } }
            graph.key(0, up(false))
            switchTo(t, "b", theirs)
            graph.key(0, up(true))
            wait(150)
            compare(writes(t).length, 0, JSON.stringify(t.app.calls))
            graph.key(0, up(false))
            tryVerify(function () { return writes(t).length > 0 })
        }

        function test_the_preamp_slider_lets_go_at_another_device() {
            var t = make({}, sound("a", mine))
            var slider = findChild(t.page, "preamp")
            reveal(t, slider)
            mousePress(slider, slider.width / 2, slider.height / 2)
            mouseMove(slider, slider.width / 4, slider.height / 2)
            verify(writes(t).length > 0)

            switchTo(t, "b", theirs, -2)
            mouseMove(slider, 0, slider.height / 2)
            mouseRelease(slider, 0, slider.height / 2)
            compare(writes(t).length, 0, JSON.stringify(t.app.calls))
            compare(slider.value, -2)
            verify(t.page.slipped({ isAutoRepeat: true }))
            verify(!t.page.slipped({ isAutoRepeat: false }))
            verify(!t.page.slipped({ isAutoRepeat: true }))
        }

        function test_the_preamp_of_a_profile_is_shown_as_it_is() {
            var t = make({}, sound("a", mine, -18))
            compare(findChild(t.page, "preamp").value, -18)
            var shown = findChild(t.page, "preampValue")
            verify(shown, "no value beside the slider")
            verify(shown.text.indexOf("18") >= 0, shown.text)
        }

        readonly property var all: ["dsp.eq.bands", "dsp.eq.enabled", "dsp.preamp-db"]
        function off(device, preamp) {
            return { "sound-of": { id: device }, dsp: { "preamp-db": preamp || 0, eq: { enabled: false, bands: mine } } }
        }

        function test_a_profile_and_its_undo_go_whole_to_one_device() {
            var t = make({}, off("a"))
            var editor = findChild(t.page, "eqEditor")
            t.app.profile = { preamp: -9, bands: theirs }
            t.app.calls = []
            editor.read("file:///x")
            var made = t.app.calls.filter(function (c) { return c.kind !== "eqFile" && c.kind !== "eqCurve" })
            compare(made.length, 1, JSON.stringify(made))
            compare(sounds(t)[0].device, "a")
            compare(Object.keys(sounds(t)[0].changes).sort(), all)

            // As the service would have it now.
            t.app.settings = JSON.stringify(sound("a", theirs, -9))
            switchUnnoticed(t, "b", mine, -18)
            findChild(t.page, "eqUndo").clicked()
            onePiece(t, "a", all)
            compare(editor.bands, mine)
            compare(findChild(t.page, "preamp").value, -18)
            verify(!findChild(t.page, "eqUndo").visible)
        }

        function test_what_is_refused_is_shown_as_it_is_now() {
            var t = make({}, sound("a", mine))
            var editor = findChild(t.page, "eqEditor")
            switchUnnoticed(t, "b", theirs, -18)
            findChild(t.page, "preset-bass").clicked()
            onePiece(t, "a", ["dsp.eq.bands"])
            compare(editor.bands, theirs)
            compare(findChild(t.page, "preamp").value, -18)
        }

        // A click or a chosen file belongs to the device it was begun on.
        function test_an_action_names_the_device_it_began_on() {
            var t = make({}, sound("a", mine))
            var editor = findChild(t.page, "eqEditor")
            var button = findChild(t.page, "preset-bass")
            reveal(t, button)
            mousePress(button)
            switchTo(t, "b", theirs)
            mouseRelease(button)
            compare(writes(t).length, 0, JSON.stringify(t.app.calls))

            var fromFile = findChild(t.page, "eqFromFile")
            editor.pick()
            findChild(t.page, "eqChooser").close()
            // The dialog took the window's focus, which the next test needs.
            root.Window.window.requestActivate()
            tryVerify(function () { return root.Window.window.active })
            switchTo(t, "c", mine)
            t.app.profile = { preamp: -9, bands: theirs }
            editor.read("file:///x")
            compare(writes(t).length, 0, JSON.stringify(t.app.calls))
            compare(editor.bands, mine)
            verify(!findChild(t.page, "eqUndo").visible)
            var said = findChild(t.page, "eqFileSaid")
            verify(said.visible, "the file was dropped without a word")
            verify(/anderes Gerät|another device/.test(said.text), said.text)
        }

        function test_every_control_names_the_device() {
            var t = make({}, sound("a", mine))
            var editor = findChild(t.page, "eqEditor")
            t.app.calls = []
            findChild(t.page, "eqAdd").clicked()
            wait(150)
            findChild(t.page, "eqRemove").clicked()
            wait(150)
            editor.typed("hz", "250")
            wait(150)
            findChild(t.page, "eqKind").activated(1)
            wait(150)
            var slider = findChild(t.page, "preamp")
            reveal(t, slider)
            mouseClick(slider, slider.width / 4, slider.height / 2)
            var toggle = findChild(t.page, "eqOn")
            reveal(t, toggle)
            mouseClick(toggle)
            verify(sounds(t).length >= 6, JSON.stringify(t.app.calls))
            compare(writes(t).length, sounds(t).length, JSON.stringify(t.app.calls))
            verify(sounds(t).every(function (s) { return s.device === "a" }))
        }

        // The sound server does not answer for a moment: nothing is another's.
        function test_an_unknown_device_is_still_the_same_one() {
            var t = make({ eqFor: { id: "a", name: "a" } }, sound("a", mine))
            var graph = findChild(t.page, "eqGraph")
            var dot = graph.handleAt(0)
            reveal(t, dot)
            var at = dot.mapToItem(graph, dot.width / 2, dot.height / 2)
            mousePress(graph, at.x, at.y)
            mouseMove(graph, at.x + 20, at.y - 10)
            wait(150)

            var held = JSON.parse(t.app.settings)
            held["sound-of"] = { id: "a", unsure: true }
            t.app.settings = JSON.stringify(held)
            t.app.status = "{}"
            t.app.calls = []
            mouseMove(graph, at.x + 60, at.y - 30)
            mouseRelease(graph, at.x + 60, at.y - 30)
            tryVerify(function () { return sounds(t).length > 0 })
            compare(sounds(t)[0].device, "a")
        }

        function test_the_undo_outlasts_an_unknown_device() {
            var t = make({ eqFor: { id: "a", name: "a" } }, sound("a", mine))
            findChild(t.page, "preset-bass").clicked()
            var held = JSON.parse(t.app.settings)
            held["sound-of"] = { id: "a", unsure: true }
            t.app.settings = JSON.stringify(held)
            t.app.status = "{}"
            verify(findChild(t.page, "eqUndo").visible)
        }

        function test_an_unknown_device_is_said() {
            var t = make({ eqFor: { id: "a", name: "a" } }, sound("a", mine))
            var usual = hint(t.app, {})
            t.app.settings = JSON.stringify({ "sound-of": { id: "a", unsure: true } })
            var unknown = hint(t.app, {})
            verify(unknown !== usual, unknown)
        }

        function test_a_device_never_known_is_said() {
            var t = make({}, {})
            var said = /noch nicht bekannt|not known yet/
            verify(said.test(t.toggle.Accessible.description), t.toggle.Accessible.description)
            // One the settings name is known, also before the player says so.
            t.app.settings = JSON.stringify({ "sound-of": { id: "a" } })
            verify(!said.test(t.toggle.Accessible.description), t.toggle.Accessible.description)
        }

        // What a preset replaced belongs to the device it was chosen on.
        function test_another_device_ends_the_undo() {
            var t = make({ eqFor: { id: "sink:a", name: "A" } }, { "sound-of": { id: "sink:a" } })
            findChild(t.page, "preset-bass").clicked()
            verify(findChild(t.page, "eqUndo").visible)
            t.app.status = JSON.stringify({ eqFor: { id: "sink:b", name: "B" } })
            t.app.settings = JSON.stringify(Object.assign(JSON.parse(t.app.settings), { "sound-of": { id: "sink:b" } }))
            verify(!findChild(t.page, "eqUndo").visible)
        }

        function test_switching_it_off_sets_the_setting() {
            var t = make({}, { "eq-per-device": true })
            t.toggle.forceActiveFocus()
            keyClick(Qt.Key_Space)
            var set = t.app.calls.filter(function (c) { return c.args[0] === "eq-per-device" })
            compare(set.length, 1)
            compare(set[0].args[1], "false")
        }
    }
}
