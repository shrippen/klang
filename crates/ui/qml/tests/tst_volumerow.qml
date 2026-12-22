import QtQuick
import QtTest

// The card's volume row against the fake app.
Item {
    id: root
    width: 460
    height: 200

    TestCase {
        name: "VolumeRow"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../VolumeRow.qml"))

        function at(volume) {
            return JSON.stringify({ output: { volume: volume } })
        }

        function open(volume) {
            var app = createTemporaryObject(fakeMaker, root, volume === undefined ? {} : { settings: at(volume) })
            verify(app, fakeMaker.errorString())
            var row = createTemporaryObject(maker, root, { app: app, width: 280 })
            verify(row, maker.errorString())
            waitForRendering(row)
            return { app: app, row: row, slider: findChild(row, "volume"), button: findChild(row, "mute") }
        }

        // The volume the last call set.
        function set(app) {
            var call = app.calls[app.calls.length - 1]
            compare(call.kind, "setSetting")
            compare(call.args[0], "output.volume")
            return JSON.parse(call.args[1])
        }

        function test_the_slider_shows_and_writes_the_setting() {
            var t = open(0.5)
            compare(t.slider.value, 0.5)
            mouseClick(t.slider, t.slider.width - 2, t.slider.height / 2)
            verify(set(t.app) > 0.9, set(t.app))
        }

        function test_without_a_setting_it_shows_the_default() {
            compare(open().slider.value, 0.8)
        }

        function test_it_follows_a_change_from_outside_after_a_drag() {
            var t = open(0.5)
            var y = t.slider.height / 2
            mouseDrag(t.slider, t.slider.width / 2, y, t.slider.width / 2 - 4, 0)
            verify(set(t.app) > 0.9, set(t.app))
            t.app.settings = at(set(t.app))
            t.app.settings = at(0.2)
            fuzzyCompare(t.slider.value, 0.2, 0.001)
        }

        function test_mute_brings_the_volume_of_before_back() {
            var t = open(0.6)
            mouseClick(t.button)
            compare(set(t.app), 0)
            t.app.settings = at(0)
            mouseClick(t.button)
            compare(set(t.app), 0.6)
        }

        function test_silent_without_a_volume_of_before_goes_to_the_default() {
            var t = open(0)
            mouseClick(t.button)
            compare(set(t.app), 0.8)
        }

        function test_the_wheel_steps_as_the_keys_do() {
            var t = open(0.5)
            mouseWheel(t.slider, t.slider.width / 2, t.slider.height / 2, 0, 120)
            fuzzyCompare(set(t.app), 0.55, 0.001)
            mouseWheel(t.button, t.button.width / 2, t.button.height / 2, 0, -120)
            fuzzyCompare(set(t.app), 0.45, 0.001)
            t.app.settings = at(0.98)
            mouseWheel(t.slider, t.slider.width / 2, t.slider.height / 2, 0, 120)
            compare(set(t.app), 1)
        }

        // A touchpad sends a notch in parts.
        function test_parts_of_a_notch_add_up() {
            var t = open(0.5)
            mouseWheel(t.slider, t.slider.width / 2, t.slider.height / 2, 0, 60)
            compare(t.app.count("setSetting"), 0)
            mouseWheel(t.slider, t.slider.width / 2, t.slider.height / 2, 0, 60)
            fuzzyCompare(set(t.app), 0.55, 0.001)
        }

        function test_icon_and_names_follow_the_level_data() {
            return [
                { tag: "silent", volume: 0, icon: "audio-volume-muted", percent: "0 %" },
                { tag: "low", volume: 0.2, icon: "audio-volume-low", percent: "20 %" },
                { tag: "medium", volume: 0.5, icon: "audio-volume-medium", percent: "50 %" },
                { tag: "high", volume: 0.8, icon: "audio-volume-high", percent: "80 %" }
            ]
        }

        function test_icon_and_names_follow_the_level(data) {
            var t = open(data.volume)
            compare(t.button.icon.name, data.icon)
            verify(t.button.text.indexOf(data.percent) >= 0, t.button.text)
            verify(t.slider.Accessible.name.indexOf(data.percent) >= 0, t.slider.Accessible.name)
        }
    }
}
