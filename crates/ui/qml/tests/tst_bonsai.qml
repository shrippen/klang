import QtQuick
import QtTest
import Kante

// Bonsai: tapping the song that already plays does not fade to it again.
Item {
    id: root
    width: 900
    height: 700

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
        name: "Bonsai"
        host: root

        // The pot's lower edge is 34 units under the root: its title sits below that.
        function test_the_roots_title_is_clear_of_the_stems() {
            var m = open("Bonsai")
            m.app.catalog = root.songs(12)
            m.app.end("catalog", "ok", "")
            var tree = findChild(m.page, "tree")
            tryVerify(function () { return tree.boxes.length > 0 })
            var title = tree.boxes.filter(function (b) { return b.node === 0 })[0]
            verify(title, "the root has no title")
            var pot = m.page.spots.pos[0].y + KanteStyle.unit(34)
            verify(title.y >= pot, "title at " + title.y + ", pot ends at " + pot)
        }

        function test_playing_song_is_not_faded_to() {
            var m = open("Bonsai", { status: JSON.stringify({ song: { id: "c0" } }) })
            m.app.catalog = root.songs(12)
            m.app.end("catalog", "ok", "")
            var own = m.page.nodes.findIndex(function (n) { return n.song.id === "c0" })
            verify(own >= 0, "the playing song is not in the tree")
            m.page.play(own)
            compare(m.app.count("fadeTo"), 0)
            var other = own === 0 ? 1 : 0
            m.page.play(other)
            compare(m.app.count("fadeTo"), 1)
        }

        // The status lags: after a tap on A, a tap on the song the status still names must
        // fade back to it.
        function test_tap_other_then_playing_fades_back() {
            var m = open("Bonsai", { status: JSON.stringify({ song: { id: "c0" } }) })
            m.app.catalog = root.songs(12)
            m.app.end("catalog", "ok", "")
            var own = m.page.nodes.findIndex(function (n) { return n.song.id === "c0" })
            var other = own === 0 ? 1 : 0
            m.page.play(other)
            m.page.play(own)
            compare(m.app.count("fadeTo"), 2)
            compare(m.app.calls.filter(function (c) { return c.kind === "fadeTo" })[1].args[0], "c0")
        }
    }
}
