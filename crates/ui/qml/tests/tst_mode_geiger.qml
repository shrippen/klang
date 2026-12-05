import QtQuick
import QtTest
import "data.js" as Data

// Geigerzaehler: the crackle comes back when a find is over or never started. (issue #46)
Item {
    id: root
    width: 900
    height: 700

    function playing(id) {
        return JSON.stringify({ song: { id: id }, position: 0 })
    }

    ModeCase {
        name: "Geiger"
        host: root

        // A page with a field, the probe on the first unheard song, and that song dug.
        function dug() {
            var m = open("Geiger")
            m.app.catalog = Data.songs("g", 4)
            m.app.end("catalog", "ok", "")
            wait(50)
            var s = m.page.pending()[0]
            m.page.probeX = s.x
            m.page.probeY = s.y
            m.page.dig()
            compare(m.page.finds.length, 1)
            compare(m.page.playing, s.id)
            m.found = s
            return m
        }

        // The old fault: a failed `fadeTo` left `playing` set, the crackle mute for the session.
        function test_failed_fade_frees_the_crackle() {
            var m = dug()
            m.app.trouble = m.found.title + ": no file"
            compare(m.page.playing, "")
        }

        // The old fault: any trouble (scrobble, server) while the find fades in freed the
        // crackle, whose scene then cut the find.
        function test_unrelated_trouble_keeps_the_find() {
            var m = dug()
            m.app.trouble = "Scrobble failed: server away"
            compare(m.page.playing, m.found.id)
        }

        // The old fault: tapping the playing find again reset `findHeard`, so when the player
        // moved on `playing` stayed set.
        function test_tapping_the_playing_find_again_still_ends_it() {
            var m = dug()
            m.app.status = playing(m.found.id)
            compare(m.page.findHeard, true)
            var fades = m.app.count("fadeTo")
            m.page.play(m.found.id)
            compare(m.app.count("fadeTo"), fades)
            m.app.status = playing("g3")
            compare(m.page.playing, "")
        }
    }
}
