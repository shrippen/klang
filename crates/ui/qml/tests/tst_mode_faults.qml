import QtQuick
import QtTest

// Small faults of single modes (issue #46), one test each.
Item {
    id: root
    width: 900
    height: 700

    // `n` songs "c0", "c1", … with scores, 200 s long.
    function songs(n) {
        var out = []
        for (var i = 0; i < n; i++) {
            out.push({ id: "c" + i, title: "Title " + i, artist: "X", album: "Al", albumId: "al",
                       energy: (i + 0.5) / n, valence: ((i * 5) % n + 0.5) / n, bpm: 100,
                       duration: 200, year: 2000, plays: 1 })
        }
        return JSON.stringify(out)
    }

    function at(id, position) {
        return JSON.stringify({ song: { id: id }, position: position, length: 200 })
    }

    ModeCase {
        name: "Sternbild"
        host: root

        // The old fault: "play again" near the end of star 1 read the old status as the start
        // and faded to star 2 at once.
        function test_replay_near_the_end_waits_for_the_start() {
            var m = open("Sternbild")
            m.app.catalog = root.songs(6)
            m.app.end("catalog", "ok", "")
            m.page.chain = [m.page.stars[0], m.page.stars[1]]
            m.app.status = root.at(m.page.stars[0].id, 199)
            m.page.play()
            m.app.status = root.at(m.page.stars[0].id, 198.9)
            compare(m.app.count("fadeTo"), 0)
            verify(!m.page.heard)
            m.app.status = root.at(m.page.stars[0].id, 0.5)
            verify(m.page.heard)
        }
    }

    ModeCase {
        name: "Tusche"
        host: root

        // The old fault: a click without a drag wiped the stroke and the seals.
        function test_click_without_drag_keeps_the_stroke() {
            var m = open("Tusche")
            m.app.catalog = root.songs(12)
            m.app.end("catalog", "ok", "")
            var line = []
            for (var i = 0; i < 10; i++) {
                line.push({ x: i / 10, y: 0.5, w: 4, v: 0.5 })
            }
            m.page.brush = line
            m.page.seals = [{ at: 0, song: { id: "c0" } }]
            mouseClick(m.page, 400, 300)
            compare(m.page.brush.length, line.length)
            compare(m.page.seals.length, 1)
        }

        function test_first_move_starts_a_new_stroke() {
            var m = open("Tusche")
            m.app.catalog = root.songs(12)
            m.app.end("catalog", "ok", "")
            m.page.brush = [{ x: 0.1, y: 0.5, w: 4, v: 0.5 }]
            m.page.seals = [{ at: 0, song: { id: "c0" } }]
            mousePress(m.page, 400, 300)
            for (var i = 1; i <= 10; i++) {
                mouseMove(m.page, 400 + i * 20, 300)
            }
            mouseRelease(m.page, 600, 300)
            verify(m.page.brush.length > 8)
            verify(m.page.brush[0].x > 0.3)
        }
    }

    ModeCase {
        name: "Bildhoeren"
        host: root

        // The old fault: hue 0 of a grey read as warm (v 0.76 for mid grey).
        function test_grey_is_neutral() {
            var m = open("Bildhoeren")
            var v = m.page.mood({ r: 128, g: 128, b: 128 }).v
            fuzzyCompare(v, 0.5, 0.02)
        }

        // The old fault: a transparent pixel (0, 0, 0, 0) counted as black.
        function test_transparent_pixels_are_skipped() {
            var m = open("Bildhoeren")
            var n = 64
            var data = []
            for (var i = 0; i < n; i++) {
                data.push(0, 0, 0, 0)
            }
            compare(m.page.mainColours(data).length, 0)
            data[0] = 200
            data[1] = 40
            data[2] = 40
            data[3] = 255
            compare(m.page.mainColours(data).length, 1)
        }
    }
}
