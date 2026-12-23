import QtQuick
import QtTest
import Kante

// "Jetzt" stands still when the song changes: the waveform keeps its room, and only the
// button under the cover turns it.
Item {
    id: root
    width: 460
    height: 1400

    TestCase {
        name: "Still"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../NowTab.qml"))

        function status(id, title, artist) {
            var song = { id: id, title: title || "Title " + id, artist: artist === undefined ? "Artist" : artist,
                         album: "Album", duration: 200, cover: "al-" + id }
            return JSON.stringify({ song: song, position: 50, length: 200, paused: false })
        }

        function open(props) {
            var app = createTemporaryObject(fakeMaker, root, { status: status("a") })
            verify(app, fakeMaker.errorString())
            var page = createTemporaryObject(maker, root, Object.assign({ app: app, width: root.width, height: root.height }, props || {}))
            verify(page, maker.errorString())
            waitForRendering(page)
            return { app: app, page: page }
        }

        function find(page, name) {
            var item = findChild(page, name)
            verify(item, name)
            return item
        }

        function wave(app, id) {
            app.wave = JSON.stringify({ id: id, points: [0.2, 0.6, 1, 0.4] })
            app.end("wave", "ok")
        }

        // The header's height and where the controls under the cover are.
        function places(page) {
            wait(50)
            var header = find(page, "coming").headerItem
            return [header.height, find(page, "play").mapToItem(header, 0, 0).y,
                    find(page, "seek").mapToItem(header, 0, 0).y].join(" ")
        }

        function test_nothing_moves_when_the_song_changes() {
            var o = open()
            wave(o.app, "a")
            var at = places(o.page)

            o.app.status = status("b", "A very long title that never fits into one line of this narrow card at all")
            compare(places(o.page), at, "b without its wave")
            wave(o.app, "b")
            compare(places(o.page), at, "b's wave")

            o.app.status = status("c", "C", "")
            compare(places(o.page), at, "c without artist")
            o.app.end("wave", "failed", "broken file")
            compare(places(o.page), at, "c's wave failed")

            o.app.status = status("d", "夜に駆ける 🌙", "ヨアソビ")
            compare(places(o.page), at, "another script")
            o.app.marks = JSON.stringify({ d: { starred: true, rating: 4 } })
            compare(places(o.page), at, "heart and stars")
        }

        function test_without_a_wave_a_flat_line_says_why() {
            var o = open()
            var shown = find(o.page, "waveDisplay")
            verify(shown.visible)
            verify(shown.height > 0)
            var flat = find(o.page, "flat")
            verify(flat.visible)
            compare(shown.Accessible.name, o.page.t("Wellenform lädt", "Loading the waveform"))
            o.app.end("wave", "failed", "broken file")
            compare(shown.Accessible.name, o.page.t("Keine Wellenform", "No waveform"))
            verify(flat.visible)
        }

        function test_the_bars_grow_and_the_old_ones_sink() {
            KanteStyle.kind = KanteStyle.Kind.Kante
            var o = open()
            var shown = find(o.page, "waveDisplay")
            wave(o.app, "a")
            tryVerify(function () { return shown.grow > 0 && shown.grow < 1 })
            tryCompare(shown, "grow", 1)

            o.app.status = status("b")
            // The old ones are on their way down, and none of them counts as played.
            compare(shown.drawnFor, "a")
            compare(find(o.page, "played").width, 0)
            tryCompare(shown, "grow", 0)
            tryVerify(function () { return shown.drawn.length === 0 })
            compare(findChild(find(o.page, "bars"), "barRepeater").count, 0)

            wave(o.app, "b")
            tryCompare(shown, "grow", 1)
            KanteStyle.kind = KanteStyle.Kind.System
        }

        function test_no_tap_turns_the_cover() {
            var o = open()
            mouseClick(find(o.page, "cover"))
            wait(50)
            compare(o.page.face, 0)

            o.page.face = 1
            o.app.lyrics = JSON.stringify({ id: "a", lines: [{ at: null, text: "one" }] })
            o.app.end("lyrics", "ok")
            var words = find(o.page, "lyrics")
            tryVerify(function () { return words.height > 0 })
            mouseClick(words, words.width / 2, words.height / 2)
            wait(50)
            compare(o.page.face, 1)

            o.page.face = 2
            var square = find(o.page, "visual")
            tryVerify(function () { return square.height > 0 })
            mouseClick(square, square.width / 2, square.height / 2)
            wait(50)
            compare(o.page.face, 2)
        }

        function test_it_is_called_a_visualizer() {
            var o = open()
            o.page.face = 1
            compare(find(o.page, "read").text, o.page.t("Visualizer zeigen", "Show the visualizer"))
            verify(find(o.page, "displayName").Accessible.name.indexOf("Visualizer: ") === 0)
            compare(find(o.page, "displayChoice").title, "Visualizer")
        }
    }
}
