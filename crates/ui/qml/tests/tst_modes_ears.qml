import QtQuick
import QtTest
import "../lang.js" as Lang

// The spatial modes: the line on what the ears miss, and how loud each voice sounds.
Item {
    id: root
    width: 900
    height: 700

    function settingsFor(hearing) { return JSON.stringify({ dsp: { hearing: hearing } }) }

    readonly property string noBinaural: Lang.t(
        "Kopfhörer gewählt, aber binaurales Hören geht auf diesem Ausgabegerät nicht (meist weder 44,1 noch 48 kHz).",
        "Headphones chosen, but binaural hearing does not work on this output device (mostly neither 44.1 nor 48 kHz).")

    // Each mode with the start of its text for speakers.
    readonly property var spatial: [
        { tag: "Dirigent", missed: Lang.t("Mit Kopfhörern hörst du die Stücke im Halbkreis", "With headphones you hear the songs spread out") },
        { tag: "Echolot", missed: Lang.t("Mit Kopfhörern hörst du auch oben, unten und hinten", "With headphones you also hear above, below and behind") },
        { tag: "Flur", missed: Lang.t("Mit Kopfhörern hörst du auch hinten:", "With headphones you also hear behind you") },
        { tag: "Klangkarte", missed: Lang.t("Mit Kopfhörern hörst du auch hinten und oben", "On headphones you also hear behind and above") },
        { tag: "Lauschen", missed: Lang.t("Mit Kopfhörern hörst du auch hinten und oben", "With headphones you also hear behind and above") },
        { tag: "Ouija", missed: Lang.t("Mit Kopfhörern kommen die Stimmen", "With headphones the voices come") },
        { tag: "Pendel", missed: Lang.t("Mit Kopfhörern kommen die Lieder", "With headphones the songs really come") },
        { tag: "Schaerfe", missed: Lang.t("Mit Kopfhörern hörst du die Tiefe", "With headphones you really hear the depth") },
        { tag: "Treppenhaus", missed: Lang.t("Mit Kopfhörern hörst du auch oben und unten", "With headphones you also hear above and below") },
        { tag: "Warp", missed: Lang.t("Mit Kopfhörern hörst du die Ringe", "With headphones you hear the rings") }
    ]

    function songs(n) {
        var out = []
        for (var i = 0; i < n; i++) {
            out.push({ id: "c" + i, title: "Title " + i, artist: "X", album: "Al", albumId: "al",
                       energy: (i + 0.5) / n, valence: ((i * 5) % n + 0.5) / n, bpm: 80 + i * 8,
                       duration: 200, year: 2000, plays: 1 })
        }
        return out
    }

    // What the modes load before they draw: a catalog, a shelf of albums and a listening log.
    function library() {
        var list = songs(12)
        var albums = list.map(function (s, i) {
            return { id: "a" + i, name: "Album " + i, artist: "X", year: 2000 + i, songs: [s], trackIds: [s.id] }
        })
        return {
            catalog: JSON.stringify(list),
            shelf: JSON.stringify(albums),
            history: JSON.stringify({ by: "navidrome", unread: 0, rows: albums.map(function (a) {
                return { year: a.year, albumId: a.id, name: a.name, artist: a.artist, hours: 3, share: 1,
                         state: "ok", reason: "", songs: a.songs, trackIds: a.trackIds }
            }) })
        }
    }

    ModeCase {
        name: "Ears"
        host: root

        // The page with its loads done, in the order a chain of loads asks for them.
        function loaded(file, props) {
            var m = open(file, Object.assign(root.library(), props))
            var ended = 0
            for (var round = 0; round < 3; round++) {
                for (var kind in m.app.pending) {
                    if (m.app.pending[kind] > ended) {
                        ended = m.app.pending[kind]
                        m.app.end(kind, "ok", "")
                    }
                }
            }
            return m
        }

        function test_speakers_data() { return root.spatial }
        function test_speakers(row) {
            var m = loaded(row.tag, { settings: root.settingsFor("speakers"), status: JSON.stringify({ binaural: false }) })
            verify(labelSays(m.page, row.missed))
            verify(!labelSays(m.page, root.noBinaural))
        }

        function test_headphones_data() { return root.spatial }
        function test_headphones(row) {
            var m = loaded(row.tag, { settings: root.settingsFor("headphones"), status: JSON.stringify({ binaural: true }) })
            verify(!labelSays(m.page, row.missed))
            verify(!labelSays(m.page, root.noBinaural))
        }

        function test_no_binaural_data() { return root.spatial }
        function test_no_binaural(row) {
            var m = loaded(row.tag, { settings: root.settingsFor("headphones"), status: JSON.stringify({ binaural: false }) })
            verify(!labelSays(m.page, row.missed))
            verify(labelSays(m.page, root.noBinaural))
        }

        // Without a line the piece takes no room, the band of its own included.
        function test_gone_without_a_line_data() { return root.spatial }
        function test_gone_without_a_line(row) {
            var m = loaded(row.tag, { settings: root.settingsFor("headphones"), status: JSON.stringify({ binaural: true }) })
            var hint = findChild(m.page, "earsHint")
            verify(hint)
            verify(!hint.visible)
            m.app.settings = root.settingsFor("speakers")
            tryCompare(hint, "visible", true)
            verify(labelSays(m.page, row.missed))
        }

        function test_heard_data() {
            return ["Dirigent", "Echolot", "Flur", "Klangkarte", "Lauschen", "Ouija", "Treppenhaus", "Warp"]
                .map(function (file) { return { tag: file } })
        }
        function test_heard(row) {
            var m = open(row.tag)
            m.app.status = JSON.stringify({ voices: [{ id: "a", level: 0.9, heard: 0.2 }, { id: "b", level: 0.8, heard: 0 }] })
            compare(m.page.heard, { a: 0.2, b: 0 })
        }

        // Wetter shows the gain of each voice, not its loudness.
        function test_wetter_gains() {
            var m = open("Wetter")
            m.app.status = JSON.stringify({ voices: [{ id: "a", level: 0.9, heard: 0.2 }] })
            compare(m.page.heard, { a: 0.9 })
        }
    }
}
