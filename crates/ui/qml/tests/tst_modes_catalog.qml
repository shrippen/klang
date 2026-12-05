import QtQuick
import QtTest
import "../lang.js" as Lang

// The modes that start from one catalog load: each must read the songs of its own load, never
// those another mode's load left in `catalog`, says why when its load failed, and has an empty
// state for a catalog without songs. `has` tells whether the mode took songs in.
Item {
    id: root
    width: 900
    height: 700

    readonly property string why: "server away"
    readonly property int songCount: 12

    // Every mode of the table: the file, what its empty state says (german, english) and what
    // shows that it took the songs.
    readonly property var modes: [
        { tag: "Wetter", empty: ["Keine Wolken", "No clouds"], has: function (p) { return p.songs.length > 0 } },
        { tag: "Klangkarte", empty: ["Keine Karte", "No map"], has: function (p) { return p.songs.length > 0 } },
        { tag: "Lauschen", empty: ["Kein Kreis", "No circle"], has: function (p) { return p.spots.length > 0 } },
        { tag: "Tusche", empty: ["Kein Papier", "No paper"], has: function (p) { return p.songs.length > 0 } },
        { tag: "Puls", empty: ["Kein Takt zu finden", "No beat to find"], has: function (p) { return p.songs.length > 0 } },
        { tag: "Bruecke", empty: ["Keine Landkarte", "No map"], has: function (p) { return p.songs.length > 0 } },
        { tag: "Schaerfe", empty: ["Keine Schärfe", "Nothing to focus"], has: function (p) { return p.lineup.length > 0 } },
        { tag: "Funkpeilung", empty: ["Kein Empfang", "No reception"], has: function (p) { return p.started } },
        { tag: "Fahrzeit", empty: ["Kein Bogen zu legen", "No arc to lay"], has: function (p) { return p.usable.length > 0 } },
        { tag: "Dirigent", empty: ["Kein Orchester", "No orchestra"], has: function (p) { return p.seats.length > 0 } },
        { tag: "Sternbild", empty: ["Kein Himmel", "No sky"], has: function (p) { return p.stars.length > 0 } },
        { tag: "Pendel", empty: ["Keine Pendel", "No pendulums"], has: function (p) { return p.swingers.length > 0 } },
        { tag: "Bonsai", empty: ["Kein Baum", "No tree"], has: function (p) { return p.started } },
        { tag: "Bildhoeren", empty: ["Keine Lieder für die Farben", "No songs for the colours"], has: function (p) { return p.songs.length > 0 } },
        { tag: "Webstuhl", empty: ["Nichts zu weben", "Nothing to weave"], has: function (p) { return p.lineup.length > 0 } },
        { tag: "Warp", empty: ["Keine analysierten Stücke", "No analysed songs"], has: function (p) { return p.songs.length > 0 } }
    ]

    function song(id) {
        return { id: id, title: "Title " + id, artist: "X", album: "Al", albumId: "al", energy: 0.5,
                 valence: 0.5, bpm: 100, duration: 200, year: 2000, plays: 1 }
    }

    // `n` songs whose energy and valence differ: "<prefix>0", "<prefix>1", …
    function songs(prefix, n) {
        var out = []
        for (var i = 0; i < n; i++) {
            var s = song(prefix + i)
            s.energy = (i + 0.5) / n
            s.valence = ((i * 5) % n + 0.5) / n
            s.bpm = 80 + i * 8
            out.push(s)
        }
        return JSON.stringify(out)
    }

    ModeCase {
        name: "Catalog"
        host: root

        function test_failed_load_says_why_data() { return root.modes }

        // The old fault: a failed load ended the wait all the same and the mode read the songs
        // another mode had left in `catalog`.
        function test_failed_load_says_why(row) {
            var m = open(row.tag, { catalog: root.songs("old", root.songCount) })
            m.app.end("catalog", "failed", root.why)
            verify(!row.has(m.page))
            verify(says(m.page, root.why))
        }

        function test_ok_load_reads_its_songs_data() { return root.modes }

        function test_ok_load_reads_its_songs(row) {
            var m = open(row.tag)
            verify(!row.has(m.page))
            m.app.catalog = root.songs("c", root.songCount)
            m.app.end("catalog", "ok", "")
            verify(row.has(m.page))
        }

        function test_empty_load_shows_empty_state_data() { return root.modes }

        function test_empty_load_shows_empty_state(row) {
            var m = open(row.tag, { catalog: root.songs("old", root.songCount) })
            m.app.end("catalog", "empty", "")
            verify(!row.has(m.page))
            verify(says(m.page, Lang.t(row.empty[0], row.empty[1])))
        }
    }
}
