import QtQuick
import QtTest
import "../lang.js" as Lang

// The modes that load a shelf (and a catalog beside it): each must read what its own load
// brought, never what another mode's load left in `shelf` or `catalog`, and must say why
// when its load failed. The fake app stands in for KlangApp; the modes are the real files.
Item {
    id: root
    width: 900
    height: 700

    readonly property int albumCount: 12
    readonly property string why: "server away"

    function song(id) { return { id: id, title: id, artist: "X", plays: 1, energy: 0.5, valence: 0.5 } }

    function songs(prefix, n) {
        var out = []
        for (var i = 0; i < n; i++) {
            out.push(song(prefix + i))
        }
        return JSON.stringify(out)
    }

    function album(id, songs) {
        return { id: id, name: id, artist: "X", plays: 3, lastPlayed: "2026-11-01", songs: songs }
    }

    // `n` albums of two songs: "a0s0", "a0s1", …
    function shelf(n) {
        var out = []
        for (var i = 0; i < n; i++) {
            out.push(album("a" + i, [song("a" + i + "s0"), song("a" + i + "s1")]))
        }
        return JSON.stringify(out)
    }

    ModeCase {
        name: "Garten"
        host: root

        // The old fault: a failed load ended the wait all the same and the mode read the
        // albums another mode had loaded last.
        function test_failed_load_does_not_read_old_shelf() {
            var m = open("Garten", { shelf: root.shelf(3) })
            m.app.end("shelf", "failed", root.why)
            compare(m.page.albums.length, 0)
            verify(says(m.page, root.why))
        }

        function test_ok_load_reads_its_shelf() {
            var m = open("Garten")
            m.app.shelf = root.shelf(3)
            m.app.end("shelf", "ok", "")
            compare(m.page.albums.length, 3)
        }

        // The most played alone may all be old: what was heard lately grows here too.
        function test_what_was_heard_lately_blooms_too() {
            var m = open("Garten")
            m.app.shelf = root.shelf(3)
            m.app.end("shelf", "ok", "")
            var asked = m.app.calls.filter(function (c) { return c.kind === "shelf" }).map(function (c) { return c.args[0] })
            compare(asked, ["frequent", "recent"])

            var late = root.album("late", [song("l0")])
            late.lastDays = 3
            m.app.shelf = JSON.stringify([JSON.parse(root.shelf(1))[0], late])
            m.app.end("shelf", "ok", "")
            compare(m.page.albums.map(function (a) { return a.id }), ["a0", "a1", "a2", "late"])
            compare(m.page.bloomCount, 1)
        }

        function test_the_garden_stays_if_the_second_load_fails() {
            var m = open("Garten")
            m.app.shelf = root.shelf(3)
            m.app.end("shelf", "ok", "")
            m.app.end("shelf", "failed", root.why)
            compare(m.page.albums.length, 3)
            verify(!says(m.page, root.why))
        }

        // One album played a thousand times does not make stubs of the others.
        function test_heights_are_eased() {
            var m = open("Garten")
            fuzzyCompare(m.page.vigorOf(1000, 1000), 1, 0.001)
            verify(m.page.vigorOf(100, 1000) > 0.3)
            compare(m.page.vigorOf(0, 1000), 0)
        }
    }

    ModeCase {
        name: "DieEine"
        host: root

        // The run-out groove's line, below the fold of a low window.
        function test_the_names_stand_while_scrolled_away() {
            var m = open("DieEine", {}, { width: 500, height: 320 })
            m.app.shelf = root.shelf(3)
            m.app.end("shelf", "ok", "")
            var long_ = "The quite long name of a song that will never fit this narrow place at all"
            m.app.status = JSON.stringify({ position: 1, song: { id: "x", title: long_ + long_, artist: "Ada", album: "" } })
            m.page.progress = m.page.songs.length
            verify(m.page.runningOut)
            var title = findChild(m.page, "nowTitle")
            var line = findChild(m.page, "nowLine")
            var area = findChild(m.page, "poster")
            verify(title && line && area)
            tryCompare(line, "visible", true)
            tryVerify(function () { return area.scrollable })
            area.contentY = 0
            verify(line.mapToItem(area, 0, 0).y > area.height, "the line is not below the fold")
            tryVerify(function () { return !title.running })
            area.contentY = line.mapToItem(area, 0, 0).y - area.height / 2
            tryVerify(function () { return title.running })
        }

        function test_failed_load_does_not_read_old_shelf() {
            var m = open("DieEine", { shelf: root.shelf(3) })
            m.app.end("shelf", "failed", root.why)
            compare(m.page.albums.length, 0)
            verify(says(m.page, root.why))
        }

        function test_ok_load_reads_its_shelf() {
            var m = open("DieEine")
            m.app.shelf = root.shelf(3)
            m.app.end("shelf", "ok", "")
            compare(m.page.albums.length, 3)
        }
    }

    ModeCase {
        name: "Atemzug"
        host: root

        // The old fault: a failed catalog load ended the wait and the mode picked the calmest
        // song of the catalog another mode had left.
        function test_failed_catalog_is_not_read() {
            var m = open("Atemzug", { catalog: JSON.stringify([root.song("old")]) })
            compare(m.app.count("catalog"), 1)
            m.app.end("catalog", "failed", root.why)
            compare(m.page.calm, null)
            compare(m.app.count("shelf"), 1)
            m.app.shelf = root.shelf(2)
            m.app.end("shelf", "ok", "")
            compare(m.page.calm.id, "a0s0")
        }

        // A player that never opens: both loads fail with the reason, the page says it.
        function test_player_never_opens_says_why() {
            var m = open("Atemzug", { ready: false, muse: false })
            compare(m.app.count("catalog"), 1)
            m.app.end("catalog", "failed", root.why)
            m.app.end("shelf", "failed", root.why)
            verify(says(m.page, root.why))
        }

        // An ok shelf of albums without songs leaves nothing to breathe with: say so.
        function test_shelf_of_empty_albums_shows_empty_state() {
            var m = open("Atemzug", { muse: false })
            compare(m.app.count("shelf"), 1)
            m.app.shelf = JSON.stringify([root.album("e0", []), root.album("e1", [])])
            m.app.end("shelf", "ok", "")
            compare(m.page.calm, null)
            verify(says(m.page, Lang.t("Kein Stück zum Atmen", "No song to breathe with")))
        }
    }

    ModeCase {
        name: "Treppenhaus"
        host: root

        // The old fault: with no player the page stayed on "loading" for good.
        function test_player_never_opens_says_why() {
            var m = open("Treppenhaus", { ready: false })
            m.app.end("shelf", "failed", root.why)
            verify(says(m.page, root.why))
            verify(!says(m.page, Lang.t("Lade das Haus", "Loading the house")))
        }

        // No energy known (sounds failed): the shelf's order, not the old catalog's energies.
        function test_failed_sounds_do_not_read_old_catalog() {
            var old = []
            for (var i = 0; i < root.albumCount; i++) {
                old.push({ id: "a" + i + "s0", energy: 1 - i / root.albumCount })
                old.push({ id: "a" + i + "s1", energy: 1 - i / root.albumCount })
            }
            var m = open("Treppenhaus", { catalog: JSON.stringify(old) })
            m.app.shelf = root.shelf(root.albumCount)
            m.app.end("shelf", "ok", "")
            compare(m.app.count("catalog"), 1)
            m.app.end("catalog", "failed", root.why)
            verify(m.page.flats.length > 0)
            verify(!m.page.ordered)
            compare(m.page.flats[0].album.id, "a0")
        }
    }

    ModeCase {
        name: "Fenster"
        host: root

        // The old fault: a failed or empty shelf load showed nothing, no reason, no empty state.
        function test_failed_load_does_not_read_old_shelf() {
            var m = open("Fenster", { shelf: root.shelf(3) })
            m.app.end("shelf", "failed", root.why)
            compare(m.page.houses.length, 0)
            verify(says(m.page, root.why))
        }

        function test_empty_load_shows_empty_state() {
            var m = open("Fenster", { shelf: root.shelf(3) })
            m.app.shelf = "[]"
            m.app.end("shelf", "empty", "")
            compare(m.page.houses.length, 0)
            verify(says(m.page, Lang.t("Keine Fenster", "No windows")))
        }

        function test_ok_load_reads_its_shelf() {
            var m = open("Fenster")
            m.app.shelf = root.shelf(3)
            m.app.end("shelf", "ok", "")
            compare(m.page.houses.length, 3)
        }

        // The energies of a failed catalog are not read: the houses stand in the shelf's order.
        function test_failed_catalog_does_not_read_old_catalog() {
            var m = open("Fenster", { catalog: JSON.stringify([{ id: "a0s0", energy: 1 }, { id: "a0s1", energy: 1 }]) })
            m.app.shelf = root.shelf(3)
            m.app.end("shelf", "ok", "")
            m.app.end("catalog", "failed", root.why)
            compare(m.page.houses.length, 3)
            compare(m.page.houses[0].album.id, "a0")
            compare(m.page.houses[0].energy, 0)
        }
    }

    ModeCase {
        name: "Feuer"
        host: root

        // The old fault: as in Fenster, a failed or empty shelf load showed nothing.
        function test_failed_load_does_not_read_old_shelf() {
            var m = open("Feuer", { shelf: root.shelf(3) })
            m.app.end("shelf", "failed", root.why)
            compare(m.page.pile.length, 0)
            verify(says(m.page, root.why))
        }

        function test_empty_load_shows_empty_state() {
            var m = open("Feuer", { shelf: root.shelf(3) })
            m.app.shelf = "[]"
            m.app.end("shelf", "empty", "")
            compare(m.page.pile.length, 0)
            verify(says(m.page, Lang.t("Kein Holz", "No wood")))
        }

        function test_ok_load_reads_its_shelf() {
            var m = open("Feuer")
            m.app.shelf = root.shelf(3)
            m.app.end("shelf", "ok", "")
            compare(m.page.pile.length, 3)
        }
    }

    ModeCase {
        name: "Geiger"
        host: root

        function catalog(n) {
            var out = []
            for (var i = 0; i < n; i++) {
                out.push({ id: "c" + i, title: "c" + i, artist: "X", plays: 0, energy: (i + 0.5) / n, valence: ((i * 5) % n + 0.5) / n })
            }
            return JSON.stringify(out)
        }

        // The field says it loads until its load is asked and answered.
        function test_waits_while_loading() {
            var m = open("Geiger")
            verify(says(m.page, Lang.t("Lade das Feld", "Loading the field")))
            m.app.catalog = catalog(root.albumCount)
            m.app.end("catalog", "ok", "")
            verify(!says(m.page, Lang.t("Lade das Feld", "Loading the field")))
        }

        function test_failed_catalog_does_not_read_old_catalog() {
            var m = open("Geiger", { catalog: catalog(root.albumCount) })
            m.app.end("catalog", "failed", root.why)
            compare(m.page.songs.length, 0)
            verify(says(m.page, root.why))
        }

        function test_ok_catalog_reads_its_songs() {
            var m = open("Geiger")
            m.app.catalog = catalog(root.albumCount)
            m.app.end("catalog", "ok", "")
            compare(m.page.songs.length, root.albumCount)
        }

        function test_empty_catalog_shows_empty_state() {
            var m = open("Geiger", { catalog: catalog(root.albumCount) })
            m.app.catalog = "[]"
            m.app.end("catalog", "empty", "")
            compare(m.page.songs.length, 0)
            verify(says(m.page, Lang.t("Kein Feld", "No field")))
        }

        // Without AudioMuse-AI the field is made of the shelf's songs.
        function test_failed_shelf_does_not_read_old_shelf() {
            var m = open("Geiger", { muse: false, shelf: root.shelf(3) })
            m.app.end("shelf", "failed", root.why)
            compare(m.page.songs.length, 0)
            verify(says(m.page, root.why))
        }

        function test_ok_shelf_reads_its_songs() {
            var m = open("Geiger", { muse: false })
            m.app.shelf = root.shelf(3)
            m.app.end("shelf", "ok", "")
            compare(m.page.songs.length, 6)
        }
    }

    ModeCase {
        name: "Haut"
        host: root

        // The old fault: "start a song" played whatever `shelf` changed to, whoever loaded it.
        function test_foreign_shelf_is_not_played() {
            var m = open("Haut")
            m.page.startSong()
            m.app.shelf = root.shelf(2)
            compare(m.app.count("playList"), 0)
        }

        function test_ok_load_plays_its_shelf() {
            var m = open("Haut")
            m.page.startSong()
            m.app.shelf = root.shelf(1)
            m.app.end("shelf", "ok", "")
            compare(m.app.count("playList"), 1)
        }

        // The old fault: an empty shelf did nothing visible.
        function test_empty_shelf_says_so() {
            var m = open("Haut")
            m.page.startSong()
            m.app.shelf = "[]"
            m.app.end("shelf", "empty", "")
            compare(m.app.count("playList"), 0)
            verify(labelSays(m.page, Lang.t("kein Album", "no album")))
        }

        // The old fault: only the general hint showed, not the reason.
        function test_failed_load_says_why() {
            var m = open("Haut", { shelf: root.shelf(2), trouble: "unrelated" })
            m.page.startSong()
            m.app.end("shelf", "failed", root.why)
            compare(m.app.count("playList"), 0)
            verify(labelSays(m.page, root.why))
        }
    }

    ModeCase {
        name: "Satz"
        host: root

        function test_waits_while_loading() {
            var m = open("Satz")
            verify(says(m.page, Lang.t("Lädt", "Loading")))
        }

        function test_empty_collection_shows_empty_state() {
            var m = open("Satz")
            m.app.catalog = "[]"
            m.app.end("catalog", "empty", "")
            verify(says(m.page, Lang.t("Keine Lieder", "No songs")))
        }

        function test_failed_catalog_does_not_read_old_catalog() {
            var m = open("Satz", { catalog: root.songs("old", 3) })
            m.app.end("catalog", "failed", root.why)
            compare(Object.keys(m.page.known).length, 0)
            verify(says(m.page, root.why))
        }

        // The old fault: any change of `catalog` was read, whoever loaded it.
        function test_foreign_catalog_is_not_read() {
            var m = open("Satz")
            m.app.catalog = root.songs("old", 3)
            compare(Object.keys(m.page.known).length, 0)
        }

        function test_ok_catalog_is_read() {
            var m = open("Satz")
            m.app.catalog = root.songs("c", 3)
            m.app.end("catalog", "ok", "")
            compare(Object.keys(m.page.known).length, 3)
            compare(m.page.found.length, 3)
        }
    }
}
