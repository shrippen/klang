import QtQuick
import QtTest
import "../modes/theke.js" as Theke
import "../modes/theke-lines.js" as Words

// The talk of the mode "Theke": what she says and what one can answer.
Item {
    id: root

    TestCase {
        name: "ThekeTalk"

        function facts(more) {
            return Object.assign({ lang: "de", hour: 15, song: true, title: "Tide", artist: "Vera", begun: [], people: [] }, more || {})
        }
        function acts(list) { return list.map(function (a) { return a.act }).join(" ") }

        function test_both_languages_have_the_same_situations_and_answers() {
            compare(Object.keys(Words.her.en).sort().join(), Object.keys(Words.her.de).sort().join())
            compare(Object.keys(Words.you.en).sort().join(), Object.keys(Words.you.de).sort().join())
            var names = /\{[a-z]+\}/g
            Object.keys(Words.her.de).forEach(function (key) {
                function used(lang) {
                    var all = Words.her[lang][key].join(" ").match(names) || []
                    return Array.from(new Set(all)).sort().join()
                }
                compare(used("en"), used("de"), key)
                verify(Words.her.de[key].length > 0 && Words.her.en[key].length > 0, key)
            })
        }

        function test_no_line_has_a_hole_and_none_repeats_at_once() {
            var memory = {}
            var last = ""
            for (var visit = 0; visit < 40; visit++) {
                var said = Theke.speak("plain", facts(), visit, memory)
                verify(said !== "" && said.indexOf("{") < 0, said)
                verify(said !== last, said)
                last = said
            }
        }

        function test_a_line_needs_its_facts() {
            for (var visit = 0; visit < 20; visit++) {
                compare(Theke.speak("often", facts(), visit, {}), "")
                verify(Theke.speak("often", facts({ plays: 14 }), visit, {}).toLowerCase().indexOf("vierzehnmal") >= 0)
            }
        }

        function test_a_large_count_reads_as_german_writes_it() {
            var said = []
            for (var visit = 0; visit < 6; visit++) {
                said.push(Theke.speak("often", facts({ plays: 142 }), visit, {}))
            }
            verify(said.every(function (line) { return line.indexOf("142-mal") >= 0 || line.indexOf("142-Mal") >= 0 }), said.join(" | "))
        }

        // Said only when AudioMuse-AI is there: it is this song that was not analysed.
        function test_the_deaf_line_blames_the_song_not_a_missing_server() {
            verify(Words.her.de.deaf.every(function (l) { return l.indexOf("Lied") >= 0 && l.indexOf("Ohne") < 0 }))
            verify(Words.her.en.deaf.every(function (l) { return l.indexOf("song") >= 0 && l.indexOf("Without") < 0 }))
        }

        function test_a_song_never_heard_says_nothing_of_the_artist() {
            Words.her.de.fresh.concat(Words.her.en.fresh).forEach(function (l) {
                verify(l.indexOf("{title}") >= 0, l)
            })
        }

        function test_a_count_of_months_begins_the_sentence_in_upper_case() {
            for (var visit = 0; visit < 12; visit++) {
                var said = Theke.speak("longMonths", facts({ days: 200, album: "A" }), visit, {})
                compare(said.charAt(0), said.charAt(0).toUpperCase(), said)
            }
        }

        function test_two_with_the_same_instrument_are_told_apart() {
            var two = [{ id: "a", name: "Ann", instrument: "guitar" }, { id: "b", name: "Bo", instrument: "guitar" }]
            var list = Theke.answers(Theke.Topic.People, facts({ people: two }))
            verify(list[0].text !== list[1].text, list[0].text)
            verify(list[0].text.indexOf("Ann") >= 0 && list[1].text.indexOf("Bo") >= 0, list[1].text)
        }

        function test_remarks_only_what_the_data_has() {
            compare(Theke.remarks(facts()).join(), "plain")
            compare(Theke.remarks(facts({ plays: 14 })).join(), "often")
            compare(Theke.remarks(facts({ plays: 0 })).join(), "fresh")
            compare(Theke.remarks(facts({ days: 800, today: new Date(2026, 11, 1) })).join(), "longAgo")
            compare(Theke.remarks(facts({ days: 40 })).join(), "plain")
            compare(Theke.remarks(facts({ year: 1969 })).join(), "old")
            compare(Theke.remarks(facts({ hour: 2 })).join(), "night")
            compare(Theke.remarks(facts({ paused: true, plays: 14 })).join(), "paused")
        }

        function test_long_ago_names_the_year_or_the_months() {
            var now = new Date(2026, 11, 1)
            verify(Theke.speak("longAgo", facts({ days: 800, today: now }), 1, {}).indexOf("2024") >= 0)
            verify(Theke.speak("longMonths", facts({ days: 200, today: now }), 1, {}).toLowerCase().indexOf("sechs") >= 0)
        }

        function test_home_has_at_most_six_answers() {
            var full = facts({ plays: 3, begun: [{ id: 1 }], people: [{ id: "v", name: "Vera" }], next: "B", undo: true })
            var list = Theke.answers(Theke.Topic.Home, full)
            compare(list.length, 6)
            compare(acts(list), "calmer harder undo picks who more")
            list.forEach(function (a) { verify(a.text !== "", a.act) })
        }

        function test_home_offers_only_what_there_is() {
            compare(acts(Theke.answers(Theke.Topic.Home, facts())), "calmer harder picks after more")
            compare(acts(Theke.answers(Theke.Topic.Home, facts({ begun: [{ id: 1 }] }))), "calmer harder begun picks more")
            compare(acts(Theke.answers(Theke.Topic.Home, facts({ paused: true }))), "resume calmer picks after more")
        }

        function test_quiet_has_a_way_on() {
            var quiet = facts({ song: false })
            compare(acts(Theke.answers(Theke.Topic.Home, quiet)), "picks surprise")
            compare(acts(Theke.answers(Theke.Topic.Home, facts({ song: false, waits: true, begun: [{ id: 1 }], laterCount: 2 }))),
                    "resume picks begun surprise later")
        }

        function test_lists_end_with_a_way_back() {
            var records = [{ id: "a", name: "A", artist: "X" }, { id: "b", name: "B", artist: "Y" }]
            var list = Theke.answers(Theke.Topic.Picks, facts({ records: records }))
            compare(acts(list), "pick pick back")
            compare(list[1].arg.id, "b")
            var many = []
            for (var i = 0; i < 9; i++) {
                many.push({ id: i, name: "N" + i, artist: "X" })
            }
            compare(Theke.answers(Theke.Topic.Hits, facts({ hits: many })).length, 6)
        }

        function test_calmer_takes_only_calmer_songs_nearest_first() {
            var catalog = [{ id: "a", energy: 0.9 }, { id: "b", energy: 0.3 }, { id: "c", energy: 0.55 }, { id: "d", energy: 0.4 }]
            var near = [{ id: "c" }, { id: "d" }, { id: "a" }, { id: "b" }]
            compare(Theke.offers(near, catalog, 0.6, Theke.Way.Calmer).join(), "d,b")
            compare(Theke.offers(near, catalog, 0.6, Theke.Way.Harder).join(), "a")
        }

        function test_people_instruments_first_each_once() {
            var song = { artists: [{ id: "v", name: "Vera" }], contributors: [
                { role: "composer", subRole: null, id: "k", name: "Kurt" },
                { role: "performer", subRole: "Cello", id: "m", name: "Mo" },
                { role: "performer", subRole: "vocals", id: "v", name: "Vera" }] }
            var list = Theke.people(song)
            compare(list.map(function (p) { return p.id }).join(), "m,v,k")
            compare(Theke.ask(list[0], "de"), "Wer spielt das Cello?")
            compare(Theke.ask(list[1], "de"), "Wer singt da?")
            compare(Theke.ask(list[2], "en"), "Who wrote this?")
            compare(Theke.ask({ name: "Vera" }, "de"), "Wer ist Vera?")
        }
    }
}
