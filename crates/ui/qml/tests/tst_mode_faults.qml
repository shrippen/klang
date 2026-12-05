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
}
