import QtQuick
import QtTest

// The length beside the place in the song: a click shows the time left, and back.
Item {
    id: root
    width: 360
    height: 100

    TestCase {
        name: "Seek"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../Seek.qml"))

        function make(settings, given) {
            var app = createTemporaryObject(fakeMaker, root, { settings: JSON.stringify(settings) })
            var seek = createTemporaryObject(maker, root, Object.assign(
                { app: app, width: 360, position: 68.7, length: 248.4, playable: true }, given || {}))
            verify(seek, maker.errorString())
            var end = findChild(seek, "length")
            return { app: app, seek: seek, end: end }
        }
        function sets(app) {
            return app.calls.filter(function (c) { return c.kind === "setSetting" })
                .map(function (c) { return c.args[0] + "=" + c.args[1] })
        }

        function test_a_click_shows_the_time_left_and_back() {
            var t = make({})
            compare(t.end.text, "4:08")
            mouseClick(t.end)
            compare(sets(t.app).join(), "time-left=true")
            // The service answers with the setting; the next window reads it too.
            t.app.settings = JSON.stringify({ "time-left": true })
            compare(t.end.text, "−3:00")
            mouseClick(t.end)
            compare(sets(t.app).join(), "time-left=true,time-left=false")
        }

        function test_the_keys_switch_it() {
            var t = make({ "time-left": true })
            t.end.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Space)
            keyClick(Qt.Key_Return)
            compare(sets(t.app).join(), "time-left=false,time-left=false")
            verify(t.end.Accessible.name.indexOf("−3:00") >= 0, t.end.Accessible.name)
        }

        // At 150 % three minutes of song last two.
        function test_the_time_left_is_that_of_the_clock() {
            var t = make({ "time-left": true })
            t.app.status = JSON.stringify({ tempo: 150 })
            compare(t.end.text, "−2:00")
        }

        function test_an_unknown_length_has_no_time_left() {
            var t = make({ "time-left": true }, { length: 0 })
            compare(t.end.text, "0:00")
            verify(!t.end.enabled)
        }

        function test_a_radio_has_no_time_left() {
            var t = make({ "time-left": true }, { live: true, length: 0 })
            compare(t.end.text, "Live")
            verify(!t.end.enabled)
        }
    }
}
