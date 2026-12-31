import QtQuick
import QtTest
import org.kde.kirigami as Kirigami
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

    // The property `history`; `by` and `unread` as for "Looking back".
    function told(rows, by, unread) {
        return JSON.stringify({ by: by || "navidrome", unread: unread || 0, rows: rows })
    }

    // What "Looking back" says where klang's log stands alone.
    readonly property string alone: Lang.t("Nur was klang gespielt hat: ", "Only what klang played: ")
    readonly property string noYes: Lang.t("Über http ist die Anmeldung", "signing in for Navidrome")
    readonly property string twoMissing: Lang.t("2 Wiedergaben fehlen", "2 plays are missing")

    Component {
        id: rowMaker
        Kirigami.PageRow { width: 800; height: 600 }
    }

    // A mode left while its history loads gives it up; once answered there is nothing to drop.
    component Leaving: ModeCase {
        host: root

        function dropped(app) { return app.calls.filter(function (c) { return c.kind === "dropHistory" }) }

        function test_leaving_gives_the_history_up() {
            var m = open(name)
            var id = m.app.pending.history
            m.page.destroy()
            tryVerify(function () { return dropped(m.app).length === 1 })
            compare(dropped(m.app)[0].args[0], id)
        }

        function test_leaving_after_the_answer_drops_nothing() {
            var m = open(name)
            m.app.history = root.told([])
            m.app.end("history", "ok", "")
            m.page.destroy()
            wait(0)
            compare(dropped(m.app).length, 0)
        }

        // As the window leaves a mode: its pages are cleared.
        function test_clearing_the_pages_gives_it_up() {
            var m = open(name)
            m.page.destroy()
            var app = createTemporaryObject(fakeMaker, root, {})
            var row = createTemporaryObject(rowMaker, root)
            var maker = Qt.createComponent(Qt.resolvedUrl("../modes/" + name + ".qml"))
            row.push(maker, { app: app, window: { arg: function (key, fallback) { return fallback } } })
            compare(app.count("history"), 1)
            row.clear()
            tryVerify(function () { return dropped(app).length === 1 })
        }
    }

    component Telling: ModeCase {
        host: root

        /** The title of the mode's empty state, and what it claims there when nothing is missing. */
        property string title
        property string claim

        function ended(rows, by, unread, settings) {
            var m = open(name, settings ? { settings: settings } : {})
            m.app.history = root.told(rows, by, unread)
            m.app.end("history", rows.length > 0 ? "ok" : "empty", "")
            return m
        }

        function test_the_years_asked_are_the_windows() {
            var m = open(name)
            var call = m.app.calls.filter(function (c) { return c.kind === "history" })[0]
            var years = JSON.parse(call.args[0])
            var year = new Date().getFullYear()
            compare(years[0][0], new Date(year, 0, 1).getTime() / 1000)
            compare(years[0][1], new Date(year + 1, 0, 1).getTime() / 1000)
            compare(years[1][1], years[0][0])
        }

        function test_an_empty_log_says_why_data() {
            return [
                { tag: "plain", by: "plain", words: root.noYes },
                { tag: "away", by: "away", words: Lang.t("Navidrome antwortet nicht", "Navidrome does not answer") },
                { tag: "refused", by: "refused", words: Lang.t("Navidrome lehnt Benutzer", "Navidrome refuses the user") },
                { tag: "unread", by: "navidrome", unread: 2, words: root.twoMissing },
            ]
        }

        function test_an_empty_log_says_why(data) {
            var m = ended([], data.by, data.unread)
            verify(says(m.page, data.words))
            verify(!says(m.page, claim))
        }

        function test_an_empty_log_with_nothing_missing_stays_as_it_was() {
            var m = ended([], "navidrome", 0)
            verify(says(m.page, claim))
            verify(!labelSays(m.page, root.alone))
        }

        function test_a_filled_log_says_it_in_a_line() {
            var rows = [root.row(2025, "a1", 5)]
            var m = ended(rows, "away", 0)
            verify(labelSays(m.page, root.alone))
            verify(!labelSays(ended(rows, "navidrome", 0).page, root.alone))
            verify(labelSays(ended(rows, "navidrome", 2).page, root.twoMissing))
        }

        // As "Looking back" asks: the yes for the server set, then the history anew.
        function test_the_way_to_the_yes_data() {
            return [ { tag: "empty", rows: [] }, { tag: "filled", rows: [root.row(2025, "a1", 5)] } ]
        }

        function test_the_way_to_the_yes(data) {
            var set = JSON.stringify({ navidrome: { url: "http://navi.lan" } })
            var m = ended(data.rows, "plain", 0, set)
            tryVerify(function () { return shown(m.page, "askPlain") !== null })
            verify(shown(m.page, "signInAnyway") === null)
            shown(m.page, "askPlain").clicked()
            verify(shown(m.page, "plainAsk").text.indexOf("http://navi.lan") >= 0)
            shown(m.page, "signInAnyway").clicked()
            var said = m.app.calls.filter(function (c) { return c.kind === "setSetting" })[0]
            compare(said.args, ["navidrome.plain-login-plays", JSON.stringify("http://navi.lan")])
            compare(m.app.count("history"), 2)
            verify(shown(m.page, "askPlain") === null)
        }

        function test_no_way_to_a_yes_where_it_is_not_missing() {
            var m = ended([], "away", 0)
            verify(shown(m.page, "askPlain") === null)
        }
    }

    Telling {
        name: "Bohrkern"
        title: Lang.t("Noch kein Kern", "No core yet")
        claim: Lang.t("Noch ist kein Hören gezählt", "No listening is counted yet")
    }
    Telling {
        name: "Flur"
        title: Lang.t("Noch kein Flur", "No hall yet")
        claim: Lang.t("Noch ist kein Hören gezählt", "No listening is counted yet")
    }

    ModeCase {
        name: "Echolot"
        host: root

        function test_an_empty_log_says_why() {
            var m = open("Echolot")
            m.app.history = root.told([], "away", 0)
            m.app.end("history", "empty", "")
            var said = m.page.notes.join(" ")
            verify(said.indexOf(root.alone) >= 0, said)
            compare(said.indexOf(Lang.t("Noch kein Hörverlauf", "No listening history yet")), -1, said)
        }

        function test_a_filled_log_says_it_too() {
            var m = open("Echolot")
            m.app.history = root.told([root.row(2025, "a1", 5)], "navidrome", 2)
            m.app.end("history", "ok", "")
            var said = m.page.notes.join(" ")
            verify(said.indexOf(root.twoMissing) >= 0, said)
        }

        function test_the_way_to_the_yes() {
            var m = open("Echolot", { settings: JSON.stringify({ navidrome: { url: "http://navi.lan" } }) })
            m.app.history = root.told([root.row(2025, "a1", 5)], "plain", 0)
            m.app.end("history", "ok", "")
            m.app.catalog = JSON.stringify([{ id: "a1s1", title: "u", artist: "X", year: 1999 }])
            m.app.end("catalog", "ok", "")
            tryVerify(function () { return shown(m.page, "askPlain") !== null })
            shown(m.page, "askPlain").clicked()
            shown(m.page, "signInAnyway").clicked()
            compare(m.app.count("history"), 2)
            compare(m.page.notes.length, 0)
        }

        function test_the_years_asked_are_the_windows() {
            var m = open("Echolot")
            var years = JSON.parse(m.app.calls.filter(function (c) { return c.kind === "history" })[0].args[0])
            compare(years[0][0], new Date(new Date().getFullYear(), 0, 1).getTime() / 1000)
        }
    }

    Leaving { name: "Bohrkern" }
    Leaving { name: "Flur" }
    Leaving { name: "Echolot" }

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
            m.app.history = root.told([root.row(2025, "a1", 5), root.row(2024, "a1", 3)])
            m.app.end("history", "ok", "")
            compare(m.page.layers.length, 2)
        }

        // A year's albums beyond those named come as one row without an album: the grey rest,
        // whatever its share. A small album among the year's most heard is a band.
        function test_the_others_of_a_year_join_the_rest() {
            var m = open("Bohrkern")
            var others = root.missing(2025, "", 10, "others", "")
            m.app.history = root.told([root.row(2025, "a1", 30), others, root.row(2025, "a2", 0.5)])
            m.app.end("history", "ok", "")
            var bands = m.page.layers[0].bands
            compare(bands.length, 3)
            compare(bands[2].rest, true)
            compare(bands[2].hours, 10)
            compare(m.page.layers[0].total, 40.5)
        }

        // Heard broadly, no album reaches 4 %: the most heard are still there to dig into.
        function test_the_most_heard_of_a_year_are_bands_of_their_own() {
            var rows = []
            for (var i = 0; i < 25; i++) {
                rows.push(root.row(2025, "a" + i, 10 - i / 100))
            }
            rows.push(root.missing(2025, "", 50, "others", ""))
            var m = open("Bohrkern")
            m.app.history = root.told(rows)
            m.app.end("history", "ok", "")
            var bands = m.page.layers[0].bands
            compare(bands.length, 7)
            compare(bands[0].albumId, "a0")
            compare(bands[5].albumId, "a5")
            compare(bands[6].rest, true)
        }

        // The tracks came with the history: a tap plays them in album order, no album load.
        function test_dig_plays_the_tracks_without_a_load() {
            var m = open("Bohrkern")
            m.app.history = root.told([root.row(2025, "a1", 5), root.row(2024, "a2", 3)])
            m.app.end("history", "ok", "")
            m.page.dig(m.page.layers[0], m.page.layers[0].bands[0])
            compare(m.app.count("album"), 0)
            compare(m.app.calls.filter(function (c) { return c.kind === "playList" })[0].args[0], JSON.stringify(["a1s0", "a1s1"]))
            compare(m.page.pick.found, true)
        }

        function test_dig_into_missing_albums_plays_nothing() {
            var m = open("Bohrkern")
            m.app.history = root.told([root.missing(2025, "a1", 5, "gone", ""), root.missing(2024, "a2", 3, "failed", root.why)])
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
            var m = open("Flur", {})
            m.app.end("history", "failed", root.why)
            verify(says(m.page, root.why))
            verify(!says(m.page, Lang.t("Noch kein Flur", "No hall yet")))
        }

        // A room's reason comes with the history, per album.
        function test_room_keeps_its_own_reason() {
            var m = open("Flur", { trouble: "unrelated" })
            m.app.history = root.told([root.missing(2024, "a1", 5, "failed", root.why), root.missing(2025, "a2", 4, "gone", "")])
            m.app.end("history", "ok", "")
            compare(m.app.count("album"), 0)
            compare(m.page.rooms[0].state, "failed")
            compare(m.page.rooms[0].reason, root.why)
            compare(m.page.rooms[1].state, "gone")
        }

        // History says ok, but no row names an album: no rooms, so the empty state, not a blank page.
        function test_history_without_albums_shows_empty_state() {
            var m = open("Flur")
            m.app.history = root.told([root.row(2024, "", 5)])
            m.app.end("history", "ok", "")
            compare(m.page.rooms.length, 0)
            verify(says(m.page, Lang.t("Noch kein Flur", "No hall yet")))
        }

        // The best song of the album, and none twice: the next room of the same album takes
        // the next one.
        function test_rooms_take_the_best_songs() {
            var m = open("Flur")
            m.app.history = root.told([root.row(2024, "a1", 5), root.row(2025, "a1", 4)])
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
            var m = open("Echolot", { ready: false })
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
            m.app.history = root.told([root.row(2024, "a1", 5), root.missing(2025, "a2", 4, "gone", ""), root.missing(2025, "a3", 3, "failed", root.why)])
            m.app.end("history", "ok", "")
            compare(m.app.count("album"), 0)
            var ask = m.app.calls.filter(function (c) { return c.kind === "catalog" })[0]
            compare(ask.args[0], JSON.stringify(["a1s1", "a1s0"]))
            verify(m.page.notes.length === 2)
        }
    }
}
