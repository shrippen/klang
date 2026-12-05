import QtQuick
import QtTest

// Echolot: the mouse wheel moves the year by whole notches.
Item {
    id: root
    width: 900
    height: 700

    ModeCase {
        name: "EcholotWheel"
        host: root

        // A page with songs of 2000 to 2010, standing at 2005.
        function loaded() {
            var songs = []
            for (var i = 0; i <= 10; i++) {
                songs.push({ id: "s" + i, title: "T" + i, artist: "X", album: "A", year: 2000 + i, energy: 0.5, valence: 0.5 })
            }
            var m = open("Echolot")
            m.app.catalog = JSON.stringify(songs)
            m.app.end("history", "empty", "")
            m.app.end("catalog", "ok", "")
            m.page.at = 2005
            return m
        }

        // One notch is 120 units; a sideways or zero delta moves nothing.
        function test_sideways_and_zero_delta_keep_the_year() {
            var m = loaded()
            mouseWheel(m.page, 5, 5, 120, 0)
            mouseWheel(m.page, 5, 5, 0, 0)
            compare(m.page.at, 2005)
        }

        // A touchpad sends many small deltas: eight of 15 are one notch.
        function test_small_deltas_add_up() {
            var m = loaded()
            for (var i = 0; i < 8; i++) {
                mouseWheel(m.page, 5, 5, 0, 15)
            }
            compare(m.page.at, 2004)
        }
    }
}
