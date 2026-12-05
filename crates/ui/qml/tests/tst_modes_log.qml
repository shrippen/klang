import QtQuick
import QtTest
import "../lang.js" as Lang

// The modes that start from the listening log (Bohrkern, Flur, Echolot): each says why when
// its load failed, also when no player ever opened, and reads only what its own load brought.
Item {
    id: root
    width: 900
    height: 700

    readonly property string why: "server away"

    // A row of the history as the player hands it out: the album with its songs, best first
    // (`trackIds` in album order), or `state` gone / failed.
    function row(year, albumId, hours) {
        return { year: year, albumId: albumId, album: "Album " + albumId, artist: "X", hours: hours,
                 state: "ok", reason: "",
                 songs: [{ id: albumId + "s1", title: "u", artist: "X", plays: 3 }, { id: albumId + "s0", title: "t", artist: "X", plays: 0 }],
                 trackIds: [albumId + "s0", albumId + "s1"] }
    }

    function missing(year, albumId, hours, state, reason) {
        var r = root.row(year, albumId, hours)
        r.state = state
        r.reason = reason
        r.songs = []
        r.trackIds = []
        return r
    }

    ModeCase {
        name: "Bohrkern"
        host: root

        // The old fault: a failed history left the page blank, the reason only at the top.
        function test_failed_history_says_why() {
            var m = open("Bohrkern")
            m.app.end("history", "failed", root.why)
            compare(m.page.layers.length, 0)
            verify(says(m.page, root.why))
        }

        function test_empty_history_says_no_core_yet() {
            var m = open("Bohrkern")
            m.app.end("history", "empty", "")
            verify(says(m.page, Lang.t("Noch kein Kern", "No core yet")))
        }

        function test_history_builds_layers() {
            var m = open("Bohrkern")
            m.app.history = JSON.stringify([root.row(2025, "a1", 5), root.row(2024, "a1", 3)])
            m.app.end("history", "ok", "")
            compare(m.page.layers.length, 2)
        }

        // The tracks came with the history: a tap plays them in album order, no album load.
        function test_dig_plays_the_tracks_without_a_load() {
            var m = open("Bohrkern")
            m.app.history = JSON.stringify([root.row(2025, "a1", 5), root.row(2024, "a2", 3)])
            m.app.end("history", "ok", "")
            m.page.dig(m.page.layers[0], m.page.layers[0].bands[0])
            compare(m.app.count("album"), 0)
            compare(m.app.calls.filter(function (c) { return c.kind === "playList" })[0].args[0], JSON.stringify(["a1s0", "a1s1"]))
            compare(m.page.pick.found, true)
        }

        function test_dig_into_missing_albums_plays_nothing() {
            var m = open("Bohrkern")
            m.app.history = JSON.stringify([root.missing(2025, "a1", 5, "gone", ""), root.missing(2024, "a2", 3, "failed", root.why)])
            m.app.end("history", "ok", "")
            m.page.dig(m.page.layers[0], m.page.layers[0].bands[0])
            compare(m.page.pick.found, false)
            m.page.dig(m.page.layers[1], m.page.layers[1].bands[0])
            compare(m.page.pick.found, null)
            compare(m.app.count("playList"), 0)
        }
    }

    ModeCase {
        name: "Flur"
        host: root

        // The old fault: with no player (or a failure) the page said "No hall yet", not why.
        function test_failed_history_says_why() {
            var m = open("Flur", { opens: false })
            m.app.end("history", "failed", root.why)
            verify(says(m.page, root.why))
            verify(!says(m.page, Lang.t("Noch kein Flur", "No hall yet")))
        }

        // A room's reason comes with the history, per album.
        function test_room_keeps_its_own_reason() {
            var m = open("Flur", { laterTrouble: "unrelated" })
            m.app.history = JSON.stringify([root.missing(2024, "a1", 5, "failed", root.why), root.missing(2025, "a2", 4, "gone", "")])
            m.app.end("history", "ok", "")
            compare(m.app.count("album"), 0)
            compare(m.page.rooms[0].state, "failed")
            compare(m.page.rooms[0].reason, root.why)
            compare(m.page.rooms[1].state, "gone")
        }

        // History says ok, but no row names an album: no rooms, so the empty state, not a blank page.
        function test_history_without_albums_shows_empty_state() {
            var m = open("Flur")
            m.app.history = JSON.stringify([root.row(2024, "", 5)])
            m.app.end("history", "ok", "")
            compare(m.page.rooms.length, 0)
            verify(says(m.page, Lang.t("Noch kein Flur", "No hall yet")))
        }

        // The best song of the album, and none twice: the next room of the same album takes
        // the next one.
        function test_rooms_take_the_best_songs() {
            var m = open("Flur")
            m.app.history = JSON.stringify([root.row(2024, "a1", 5), root.row(2025, "a1", 4)])
            m.app.end("history", "ok", "")
            compare(m.app.count("album"), 0)
            compare(m.page.rooms[0].state, "ok")
            compare(m.page.rooms[0].song.id, "a1s1")
            compare(m.page.rooms[1].song.id, "a1s0")
        }
    }

    ModeCase {
        name: "Echolot"
        host: root

        // The old fault: with no player the chain hung on its first step for good.
        function test_player_never_opens_chain_ends_with_reason() {
            var m = open("Echolot", { ready: false, opens: false })
            compare(m.app.count("history"), 1)
            m.app.end("history", "failed", root.why)
            compare(m.app.count("catalog"), 1)
            m.app.end("catalog", "failed", root.why)
            compare(m.page.songs.length, 0)
            verify(says(m.page, Lang.t("Nichts zu orten", "Nothing to locate")))
        }

        // A failed catalog is not read: the songs another mode left in `catalog` are not shown.
        function test_failed_catalog_does_not_read_old_catalog() {
            var old = [{ id: "old", title: "Old", artist: "X", year: 1999, energy: 0.5, valence: 0.5 }]
            var m = open("Echolot", { catalog: JSON.stringify(old) })
            m.app.end("history", "empty", "")
            m.app.end("catalog", "failed", root.why)
            compare(m.page.songs.length, 0)
        }

        // The songs of the top albums come with the history: the best `perAlbum` of each are
        // asked for their sounds, no album is loaded, and albums that are missing are noted.
        function test_history_songs_go_straight_to_the_sounds() {
            var m = open("Echolot")
            m.app.history = JSON.stringify([root.row(2024, "a1", 5), root.missing(2025, "a2", 4, "gone", ""), root.missing(2025, "a3", 3, "failed", root.why)])
            m.app.end("history", "ok", "")
            compare(m.app.count("album"), 0)
            var ask = m.app.calls.filter(function (c) { return c.kind === "catalog" })[0]
            compare(ask.args[0], JSON.stringify(["a1s1", "a1s0"]))
            verify(m.page.notes.length === 2)
        }
    }
}
