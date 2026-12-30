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

        // What a preset replaced belongs to the device it was chosen on.
        function test_another_device_ends_the_undo() {
            var t = make({ eqFor: { id: "sink:a", name: "A" } })
            findChild(t.page, "preset-bass").clicked()
            verify(findChild(t.page, "eqUndo").visible)
            t.app.status = JSON.stringify({ eqFor: { id: "sink:b", name: "B" } })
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
