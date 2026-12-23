import QtQuick
import QtTest

// The waveform over the seek slider in "Jetzt", against the fake app.
Item {
    id: root
    width: 460
    height: 1400

    TestCase {
        name: "Waveform"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../NowTab.qml"))

        readonly property int length: 200

        function status(position) {
            var song = { id: "a", title: "Title", artist: "Artist", album: "Album", duration: length, cover: "al" }
            return JSON.stringify({ song: song, position: position, length: length, paused: false })
        }

        function open() {
            var app = createTemporaryObject(fakeMaker, root, { status: status(50) })
            verify(app, fakeMaker.errorString())
            var page = createTemporaryObject(maker, root, { app: app, width: root.width, height: root.height })
            verify(page, maker.errorString())
            waitForRendering(page)
            return { app: app, page: page }
        }

        function find(page, name) {
            var item = findChild(page, name)
            verify(item, name)
            return item
        }

        function points(n) {
            var out = []
            for (var i = 0; i < n; i++) {
                out.push(0.2 + 0.8 * (i % 5) / 4)
            }
            return out
        }

        function test_song_asks_for_its_wave() {
            var o = open()
            compare(o.app.calls.filter(function (c) { return c.kind === "wave" }).map(function (c) { return c.args[0] }).join(" "), "a")
        }

        function test_without_data_there_are_no_bars() {
            var o = open()
            compare(find(find(o.page, "bars"), "barRepeater").count, 0)
            compare(find(o.page, "seek").visible, true)
            o.app.end("wave", "failed", "no file")
            compare(find(find(o.page, "bars"), "barRepeater").count, 0)
        }

        function test_data_shows_bars_and_a_click_at_half_seeks_to_half() {
            var o = open()
            o.app.wave = JSON.stringify({ id: "a", points: points(60) })
            o.app.end("wave", "ok")
            waitForRendering(o.page)
            var area = find(o.page, "wave")
            verify(area.visible)
            compare(find(find(o.page, "bars"), "barRepeater").count, 60)

            mouseClick(area, area.width / 2, area.height / 2)
            var call = o.app.calls[o.app.calls.length - 1]
            compare(call.kind, "seek")
            fuzzyCompare(call.args[0], length / 2, 1)
        }

        function test_the_wave_of_another_song_is_not_shown() {
            var o = open()
            o.app.wave = JSON.stringify({ id: "b", points: points(60) })
            o.app.end("wave", "ok")
            compare(find(find(o.page, "bars"), "barRepeater").count, 0)
        }
    }
}
