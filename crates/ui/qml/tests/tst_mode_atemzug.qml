import QtQuick
import QtTest
import "../lang.js" as Lang
import "data.js" as Data

// Atemzug: its empty state, and its measure of the breath. (issue #46)
Item {
    id: root
    width: 900
    height: 700

    ModeCase {
        name: "Atemzug"
        host: root

        // The old fault: the empty state blamed AudioMuse-AI while no player was open.
        function test_empty_state_does_not_blame_muse_before_the_player_opens() {
            var m = open("Atemzug", { ready: false, muse: false })
            m.app.end("catalog", "ok", "")
            m.app.end("shelf", "ok", "")
            verify(says(m.page, Lang.t("Kein Stück zum Atmen", "No song to breathe with")))
            verify(!says(m.page, "AudioMuse-AI"))
        }

        function test_empty_state_blames_muse_when_the_player_is_open() {
            var m = open("Atemzug", { ready: true, muse: false })
            m.app.end("shelf", "ok", "")
            verify(says(m.page, "AudioMuse-AI"))
        }

        // The old fault: after a pause over `cycleMaxS` the old breaths stayed in the mean.
        function test_a_long_pause_starts_the_measure_anew() {
            var m = open("Atemzug")
            m.app.catalog = Data.songs("a", 3)
            m.app.end("catalog", "ok", "")
            m.page.advance(1)
            m.page.down()
            m.page.up()
            m.page.advance(5)
            m.page.down()
            compare(m.page.cycles.length, 1)
            m.page.up()
            m.page.advance(m.page.cycleMaxS + 1)
            m.page.down()
            compare(m.page.cycles.length, 0)
        }

        function labelOf(item, text) {
            if (item.text === text && item.contentWidth !== undefined) {
                return item
            }
            for (var i = 0; i < item.children.length; i++) {
                var found = labelOf(item.children[i], text)
                if (found) {
                    return found
                }
            }
            return null
        }

        // The word stays inside the lung's ring, at its smallest too.
        function test_the_word_stays_inside_its_ring_data() {
            return [ { tag: "wide", width: 1100 }, { tag: "narrow", width: 520 } ]
        }
        function test_the_word_stays_inside_its_ring(data) {
            var m = open("Atemzug")
            m.page.width = data.width
            m.page.height = 700
            m.app.catalog = Data.songs("a", 3)
            m.app.end("catalog", "ok", "")
            waitForRendering(m.page)
            var word = labelOf(m.page, m.page.word)
            var corner = Math.hypot(word.contentWidth, word.contentHeight) * word.scale
            var ring = 2 * m.page.radius * m.page.lungEmpty
            verify(corner <= ring, "the word spans " + corner + " px, the ring " + ring)
        }
    }
}
