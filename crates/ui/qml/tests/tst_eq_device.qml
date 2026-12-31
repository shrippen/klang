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
            return { "eq-device": device, dsp: { "preamp-db": preamp || 0, eq: { enabled: true, bands: bands } } }
        }
        // As the service does: settings and status name the new device.
        function switchTo(t, device, bands, preamp) {
            t.app.settings = JSON.stringify(sound(device, bands, preamp))
            t.app.status = JSON.stringify({ eqFor: { id: device, name: device } })
            t.app.calls = []
        }
        function writes(t) {
            return t.app.calls.filter(function (c) { return c.kind === "setSetting" })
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

        // What a preset replaced belongs to the device it was chosen on.
        function test_another_device_ends_the_undo() {
            var t = make({ eqFor: { id: "sink:a", name: "A" } }, { "eq-device": "sink:a" })
            findChild(t.page, "preset-bass").clicked()
            verify(findChild(t.page, "eqUndo").visible)
            t.app.status = JSON.stringify({ eqFor: { id: "sink:b", name: "B" } })
            t.app.settings = JSON.stringify(Object.assign(JSON.parse(t.app.settings), { "eq-device": "sink:b" }))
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
