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

    function row(year, albumId, hours) {
        return { year: year, albumId: albumId, album: "Album " + albumId, artist: "X", hours: hours }
    }

    function album(id) {
        return { id: id, name: id, artist: "X", plays: 1,
                 songs: [{ id: id + "s0", title: "t", artist: "X", plays: 2 }, { id: id + "s1", title: "u", artist: "X", plays: 1 }] }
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

        // Guards a relapse: a room's reason comes from its own load, not from `trouble`, which
        // a later message may overwrite. (The old core set `trouble` right before `busy` went
        // empty, so the old Flur was not shown wrong by this.)
        function test_room_keeps_its_own_reason() {
            var m = open("Flur", { laterTrouble: "unrelated" })
            m.app.history = JSON.stringify([root.row(2024, "a1", 5), root.row(2025, "a2", 4)])
            m.app.end("history", "ok", "")
            compare(m.app.count("album"), 1)
            m.app.end("album", "failed", root.why)
            compare(m.app.count("album"), 2)
            compare(m.page.rooms[0].state, "failed")
            compare(m.page.rooms[0].reason, root.why)
        }

        // History says ok, but no row names an album: no rooms, so the empty state, not a blank page.
        function test_history_without_albums_shows_empty_state() {
            var m = open("Flur")
            m.app.history = JSON.stringify([root.row(2024, "", 5)])
            m.app.end("history", "ok", "")
            compare(m.page.rooms.length, 0)
            verify(says(m.page, Lang.t("Noch kein Flur", "No hall yet")))
        }

        function test_rooms_load_one_after_the_other() {
            var m = open("Flur")
            m.app.history = JSON.stringify([root.row(2024, "a1", 5)])
            m.app.end("history", "ok", "")
            m.app.shelf = JSON.stringify([root.album("a1")])
            m.app.end("album", "ok", "")
            compare(m.page.rooms[0].state, "ok")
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
    }
}
