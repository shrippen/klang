import QtQuick
import QtTest

// Modes that ask the player for the nearest songs and keep only their own: the player's
// catalog may hold songs the page left out, and the page must still get its full count.
Item {
    id: root
    width: 900
    height: 700

    readonly property int songCount: 12
    // Fewer than the songs of the page, else asking for as many as the page has still falls short.
    readonly property var foreignIds: ["x0", "x1", "x2", "x3"]

    // `n` songs "c0", "c1", … with differing energy and valence.
    function songs(n) {
        var out = []
        for (var i = 0; i < n; i++) {
            out.push({ id: "c" + i, title: "Title " + i, artist: "X", album: "Al", albumId: "al",
                       energy: (i + 0.5) / n, valence: ((i * 5) % n + 0.5) / n, bpm: 80 + i * 8,
                       duration: 200, year: 2000, plays: 1 })
        }
        return JSON.stringify(out)
    }

    ModeCase {
        name: "NearestCount"
        host: root

        function load(file, props) {
            var m = open(file, props)
            m.app.catalog = root.songs(root.songCount)
            m.app.end("catalog", "ok", "")
            return m
        }

        function test_bonsai_branches() {
            var m = load("Bonsai", { foreign: root.foreignIds })
            compare(m.page.nodes[0].kids.length, m.page.branchCount)
        }

        function test_deck_like() {
            var m = load("Deck", { foreign: root.foreignIds, status: JSON.stringify({ song: { id: "c0" } }) })
            m.page.run("like")
            compare(m.page.results.length, m.page.likeCount)
        }

        function test_webstuhl_threads() {
            var m = load("Webstuhl", { foreign: root.foreignIds })
            compare(m.page.lineup.length, m.page.threads)
        }
    }
}
