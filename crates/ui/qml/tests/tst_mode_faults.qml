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

        // The fade begins where the engine has rendered to, `ahead` seconds past what is
        // heard: planned by the place heard, the star would end before its fade did.
        function test_the_fade_counts_what_is_rendered_already() {
            var m = open("Sternbild")
            m.app.catalog = root.songs(6)
            m.app.end("catalog", "ok", "")
            m.page.chain = [m.page.stars[0], m.page.stars[1]]
            m.page.play()
            // The player tells again and again; the first word only names the song.
            m.app.status = root.at(m.page.stars[0].id, 0.5)
            m.app.status = root.at(m.page.stars[0].id, 0.6)
            verify(m.page.heard)
            var fade = m.page.fadeOf(1)
            var due = 200 - fade - m.page.leadS
            var status = JSON.parse(root.at(m.page.stars[0].id, due - 0.8))
            status.ahead = 1
            m.app.status = JSON.stringify(status)
            compare(m.app.count("fadeTo"), 1)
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

    ModeCase {
        name: "Ouija"
        host: root

        // The first item below `item` that has the property `prop`.
        function findWith(item, prop) {
            for (var i = 0; i < item.children.length; i++) {
                var c = item.children[i]
                if (c[prop] !== undefined) {
                    return c
                }
                var f = findWith(c, prop)
                if (f) {
                    return f
                }
            }
            return null
        }

        // The old fault: set once, at the board's first small height, it ended up out of sight.
        function test_the_planchette_stays_below_the_letters() {
            var m = open("Ouija")
            var board = findWith(m.page, "typed")
            m.page.height = 150
            wait(20)
            m.page.height = 700
            m.page.width = 900
            tryVerify(function () { return Math.abs(board.py / board.height - 0.78) < 0.02 }, 2000, board.py + " of " + board.height)
            verify(Math.abs(board.px / board.width - 0.5) < 0.02, board.px + " of " + board.width)
        }

        // The old fault: a typed letter whose target the pointer left before the planchette
        // arrived kept its mark, so resting on it later wrote nothing.
        function test_typed_mark_drops_on_a_new_target() {
            var m = open("Ouija")
            var board = findWith(m.page, "typed")
            verify(board)
            board.forceActiveFocus()
            keyClick("a")
            compare(m.page.word, "A")
            var away = board.mapToItem(m.page, board.width / 2, board.height * 0.9)
            mouseMove(m.page, away.x, away.y)
            // Two moves within one frame may arrive as one.
            wait(50)
            var x = m.page.letterX(0, board.width) + board.mapToItem(m.page, 0, 0).x
            var y = m.page.letterY(0, board.height) + board.mapToItem(m.page, 0, 0).y
            mouseMove(m.page, x, y)
            tryVerify(function () { return m.page.word === "AA" }, 5000, "word " + m.page.word)
        }

        // A typed letter is written once, however long the planchette rests on it, and a
        // jitter of the target inside the letter does not make it count again.
        function test_typed_letter_is_written_once() {
            var m = open("Ouija")
            var board = findWith(m.page, "typed")
            board.forceActiveFocus()
            keyClick("a")
            tryVerify(function () { return board.arrived }, 5000)
            wait(m.page.dwellS * 1000 + 300)
            compare(m.page.word, "A")
            var at = board.mapToItem(m.page, m.page.letterX(0, board.width), m.page.letterY(0, board.height))
            mouseMove(m.page, at.x + 1, at.y)
            mouseMove(m.page, at.x, at.y + 1)
            wait(m.page.dwellS * 1000 + 500)
            compare(m.page.word, "A")
        }

        // The old fault: the focus stayed on the button after a quick word.
        function test_quick_word_gives_the_focus_back() {
            var m = open("Ouija")
            var board = findWith(m.page, "typed")
            var button = findWith(m.page, "emphasis")
            verify(board && button)
            button.forceActiveFocus()
            verify(!board.activeFocus)
            var word = m.page.quickWords[0]
            var quick = findQuick(m.page, m.page.t(word.de, word.en))
            verify(quick)
            quick.clicked()
            verify(board.activeFocus)
        }

        function findQuick(item, text) {
            for (var i = 0; i < item.children.length; i++) {
                var c = item.children[i]
                if (c.text === text && c.clicked) {
                    return c
                }
                var f = findQuick(c, text)
                if (f) {
                    return f
                }
            }
            return null
        }

        // The old fault: the send timer ran on after the voices were as near as they get.
        function test_send_timer_stops_at_full_nearness() {
            var m = open("Ouija")
            m.page.playedS = m.page.closeS
            m.page.answers = [{ song: { id: "c0" }, seat: 0 }]
            wait(m.page.sendMs * 3)
            var sent = m.app.count("scene")
            verify(sent > 0)
            wait(m.page.sendMs * 4)
            compare(m.app.count("scene"), sent)
        }
    }

    ModeCase {
        name: "Schaerfe"
        host: root

        // The old fault: the dashes of the focus plane counted below 0 before the page had a
        // width.
        function test_no_width_yet_gives_no_warning() {
            failOnWarning(/Model size of -\d+ is less than 0/)
            open("Schaerfe")
        }
    }

    ModeCase {
        name: "Pendel"
        host: root

        // The old fault: backIn was never 0, so "In step" never showed.
        function test_back_in_is_zero_at_the_start_of_a_wave() {
            var m = open("Pendel")
            m.page.swinging = true
            m.page.el = 0.2
            compare(m.page.backIn, 0)
            m.page.el = m.page.waveS + 0.2
            compare(m.page.backIn, 0)
            m.page.el = 30.5
            compare(m.page.backIn, 30)
        }

        // The old fault: send() used the 33 ms timer's time, up to 33 ms behind.
        function test_send_uses_the_real_time() {
            var m = open("Pendel")
            m.page.swingers = [{ song: { id: "c0" }, muted: false }]
            m.page.beganMs = Date.now() - 10300
            m.page.el = 0
            m.page.swinging = true
            m.page.send()
            var sent = JSON.parse(m.app.calls[m.app.calls.length - 1].args[0])
            var want = m.page.parts((Date.now() - m.page.beganMs) / 1000 + m.page.leadS, false)
            fuzzyCompare(sent[0].place.x, want[0].place.x, 0.1)
        }
    }
}
