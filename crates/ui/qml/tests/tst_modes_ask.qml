import QtQuick
import QtTest
import "../lang.js" as Lang

// The modes that ask AudioMuse-AI or load a catalog on request (Haiku, Deck, Ouija): each
// follows only its own load, says why one failed, and reads a catalog only from its own load.
Item {
    id: root
    width: 900
    height: 700

    readonly property string why: "server away"

    function song(id) {
        return { id: id, title: "Title " + id, artist: "X", energy: 0.5, valence: 0.5, tempo: 100 }
    }

    function songs(prefix, n) {
        var out = []
        for (var i = 0; i < n; i++) {
            out.push(song(prefix + i))
        }
        return JSON.stringify(out)
    }

    ModeCase {
        name: "Haiku"
        host: root

        // The old fault: the text came from `trouble`, which a later message overwrites.
        function test_failed_search_says_its_own_reason() {
            var m = open("Haiku", { trouble: "unrelated" })
            m.page.ask()
            compare(m.app.count("describe"), 1)
            m.app.end("describe", "failed", root.why)
            verify(labelSays(m.page, Lang.t("fehlgeschlagen: ", "failed: ") + root.why))
        }

        // A search failed for want of a player reports again with the answer once one opens:
        // the failure is no longer shown.
        function test_answer_after_a_failure_clears_it() {
            var m = open("Haiku")
            m.page.ask()
            m.app.end("describe", "failed", root.why)
            m.app.described = root.songs("h", 2)
            m.app.end("describe", "ok", "")
            verify(!m.page.failedAsk)
            compare(m.page.found.length, 2)
        }

        // The poem turned while a search ran: its answer is for the old poem and must not
        // play; the search of the new poem follows after the settle delay.
        function test_answer_to_old_poem_is_not_played() {
            var m = open("Haiku")
            m.page.ask()
            m.page.turn(0, 1)
            m.app.described = root.songs("h", 2)
            m.app.end("describe", "ok", "")
            compare(m.app.count("playList"), 0)
            compare(m.page.found.length, 0)
        }

        // The old fault of #41: a load of another mode (an id the page did not ask) is no end
        // of the page's search. Fixed by the id check in LoadState; kept as a guard.
        function test_foreign_load_is_not_the_end_of_the_search() {
            var m = open("Haiku")
            m.page.ask()
            m.app.loaded(m.app.lastId + 100, "catalog", "failed", root.why)
            verify(m.page.awaiting)
            verify(!m.page.failedAsk)
        }

        function test_answer_is_read_after_ok() {
            var m = open("Haiku")
            m.page.ask()
            m.app.described = root.songs("h", 2)
            m.app.end("describe", "ok", "")
            compare(m.page.found.length, 2)
        }
    }

    ModeCase {
        name: "Ouija"
        host: root

        // The old fault: after "Verabschieden" the player's `busy` still said "describe" and
        // blocked the next question until it ended.
        function test_question_after_farewell_is_asked() {
            var m = open("Ouija")
            m.page.word = "RAIN"
            m.page.ask("")
            compare(m.app.count("describe"), 1)
            m.page.farewell()
            m.page.word = "SUN"
            m.page.ask("")
            compare(m.app.count("describe"), 2)
        }

        // As in Haiku: the answer after a failure clears it.
        function test_answer_after_a_failure_clears_it() {
            var m = open("Ouija")
            m.page.word = "RAIN"
            m.page.ask("")
            m.app.end("describe", "failed", root.why)
            m.app.described = root.songs("o", 2)
            m.app.end("describe", "ok", "")
            verify(!m.page.askFailed)
            compare(m.page.answers.length, 2)
        }

        // The dropped question's answer, arriving late, is not played.
        function test_answer_of_a_dropped_question_is_ignored() {
            var m = open("Ouija")
            m.page.word = "RAIN"
            m.page.ask("")
            var first = m.app.pending.describe
            m.page.farewell()
            m.app.described = root.songs("o", 2)
            m.app.loaded(first, "describe", "ok", "")
            compare(m.page.answers.length, 0)
        }
    }

    ModeCase {
        name: "Deck"
        host: root

        // The old fault: the catalog's end also ended a search that was out, and the stale
        // `described` of another mode was shown as its answer.
        function test_catalog_end_does_not_end_a_search() {
            var m = open("Deck", { described: root.songs("stale", 1) })
            m.page.run("search rain")
            compare(m.app.count("describe"), 1)
            m.app.catalog = root.songs("c", 3)
            m.app.end("catalog", "ok", "")
            verify(m.page.known.stale === undefined)
            m.app.described = root.songs("found", 1)
            m.app.end("describe", "ok", "")
            verify(m.page.known.found0 !== undefined)
        }

        // The old fault: `songs` bound to `catalog`, so while its own load ran (and after it
        // failed) the terminal listed the catalog another mode had loaded.
        function test_songs_are_not_the_old_catalog() {
            var m = open("Deck", { catalog: root.songs("old", 3) })
            compare(m.page.songs.length, 0)
            m.page.run("ls")
            compare(m.page.known.old0, undefined)
            m.app.end("catalog", "failed", root.why)
            compare(m.page.songs.length, 0)
        }

        function test_songs_are_the_catalog_after_ok() {
            var m = open("Deck")
            m.app.catalog = root.songs("c", 3)
            m.app.end("catalog", "ok", "")
            compare(m.page.songs.length, 3)
        }
    }

    ModeCase {
        name: "Warp"
        host: root

        // The catalog's end sends the first word; its search ends with `described`.
        function ready(m) {
            m.app.catalog = root.songs("w", 6)
            m.app.end("catalog", "ok", "")
            compare(m.app.count("describe"), 1)
        }

        // A failed search says so on the page and reads no `described` left by another mode.
        function test_failed_search_does_not_read_old_answer() {
            var m = open("Warp", { described: root.songs("w", 3) })
            ready(m)
            m.app.end("describe", "failed", root.why)
            compare(m.page.stops.length, 0)
            verify(labelSays(m.page, Lang.t("Die Suche ließ sich nicht ausführen", "The search could not be run")))
        }

        function test_empty_search_says_nothing_found() {
            var m = open("Warp")
            ready(m)
            m.app.described = "[]"
            m.app.end("describe", "empty", "")
            compare(m.page.stops.length, 0)
            verify(labelSays(m.page, Lang.t("fand zu", "found nothing for")))
        }
    }

    ModeCase {
        name: "Satz"
        host: root

        // The catalog's end shows the nearest songs; the text search follows after its delay.
        function ready(m) {
            m.app.catalog = root.songs("s", 6)
            m.app.end("catalog", "ok", "")
            tryCompare(m.app, "lastId", 2)
            compare(m.app.count("describe"), 1)
        }

        // The old fault: a failed search kept the waiting flag set.
        function test_failed_search_stops_waiting() {
            var m = open("Satz")
            ready(m)
            verify(m.page.awaiting)
            m.app.end("describe", "failed", root.why)
            verify(!m.page.awaiting)
        }

        // The old fault: any change of `described` was taken as the answer.
        function test_foreign_answer_is_not_read() {
            var m = open("Satz")
            ready(m)
            var before = m.page.foundKey
            m.app.described = root.songs("x", 3)
            compare(m.page.foundKey, before)
        }

        function test_ok_answer_is_read() {
            var m = open("Satz")
            ready(m)
            m.app.described = root.songs("d", 3)
            m.app.end("describe", "ok", "")
            verify(!m.page.awaiting)
            compare(m.page.foundKey, "d0,d1,d2")
        }
    }
}
