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

        // A mode in between builds the card anew.
        function test_a_row_built_anew_still_knows_the_volume_of_before() {
            mouseClick(open(0.2).button)
            var t = open(0)
            mouseClick(t.button)
            compare(set(t.app), 0.2)
        }

        // Not the default: that may be far louder than what was heard.
        function test_silent_without_a_volume_of_before_comes_back_softly() {
            var t = open(0)
            mouseClick(t.button)
            compare(set(t.app), 0.3)
        }

        // Muted loud, turned up softly by hand, turned down: what was heard last counts.
        function test_a_volume_set_by_hand_forgets_the_one_of_before() {
            var t = open(0.9)
            mouseClick(t.button)
            t.app.settings = at(0)
            t.app.settings = at(0.1)
            t.app.settings = at(0)
            mouseClick(t.button)
            compare(set(t.app), 0.3)
        }

        // The service keeps an f32: four steps down from 0.2 must not leave a rest that is
        // shown as silent but muted as if it were heard.
        function test_steps_down_end_in_silence() {
            var t = open(Math.fround(0.2))
            for (var i = 0; i < 4; i++) {
                mouseWheel(t.slider, t.slider.width / 2, t.slider.height / 2, 0, -120)
                t.app.settings = at(Math.fround(set(t.app)))
            }
            compare(set(t.app), 0)
            compare(t.button.icon.name, "audio-volume-muted")
        }

        Component {
            id: scroller
            Flickable {
                property var app
                property alias row: inner
                width: 300; height: 100; contentHeight: 400
                Loader {
                    id: inner
                    y: 20
                    width: 280
                    Component.onCompleted: setSource("../VolumeRow.qml", { app: parent.parent.app, within: parent.parent })
                }
            }
        }

        // Scrolling a list brings the row under the pointer: the wheel goes on with the list.
        function test_the_wheel_stays_with_a_list_that_scrolls() {
            var app = createTemporaryObject(fakeMaker, root, { settings: at(0.5) })
            var list = createTemporaryObject(scroller, root, { app: app })
            waitForRendering(list)
            list.contentY = 10
            mouseWheel(list, 150, 25, 0, 120)
            compare(app.count("setSetting"), 0)
            verify(list.contentY < 10, list.contentY)
            // The list comes to rest first.
            tryCompare(list, "moving", false)
            wait(500)
            mouseWheel(list, 150, 25, 0, 120)
            compare(app.count("setSetting"), 1)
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
