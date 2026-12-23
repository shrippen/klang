import QtQuick
import QtTest
import "../albumfilter.js" as Filter
import "../lang.js" as Lang

// The pure part of the album filters: match, facets, two-key sort, names, kept filters.
TestCase {
    name: "AlbumFilter"

    function album(id, more) {
        return Object.assign({ id: id, name: id, artist: "Ada", year: 2001, genre: "Jazz", plays: 0,
                               lastDays: null, starred: false, rating: 0 }, more || {})
    }

    function pick(kind, value) { return { kind: kind, value: value } }
    function by(key, desc) { return { key: key, desc: !!desc } }

    function ids(list, picks, order) {
        var view = Filter.view(Filter.prepare(list), picks, order || [by("name"), by("year")])
        return view.albums.map(function (one) { return one.id }).join(" ")
    }

    function counts(list, picks, kind) {
        var facets = Filter.view(Filter.prepare(list), picks, Filter.defaultOrder()).facets
        return facets[kind].map(function (one) { return one.value + ":" + one.count }).join(" ")
    }

    readonly property var shelf: [
        album("a", { genre: "Jazz", year: 1998, labels: ["Kompakt"], types: ["ep"] }),
        album("b", { genre: "Soul", year: 2003, originalYear: 1971, moods: ["calm"] }),
        album("c", { genre: "Techno", genres: ["Techno", "Jazz"], year: 2021, starred: true, rating: 4 }),
        album("d", { genre: "Jazz", year: 2022, lastDays: 3, compilation: true, rating: 2 }),
        album("e", { genre: "Folk", year: null, lastDays: 400 })
    ]

    function test_values_of_one_kind_are_or_kinds_are_and() {
        compare(ids(shelf, [pick("genre", "Jazz"), pick("genre", "Soul")]), "a b c d")
        compare(ids(shelf, [pick("genre", "Jazz"), pick("genre", "Soul"), pick("decade", 2020)]), "c d")
        compare(ids(shelf, []), "a b c d e")
    }

    function test_each_kind_reads_its_key() {
        compare(ids(shelf, [pick("decade", 1970)]), "b", "the original year counts")
        compare(ids(shelf, [pick("genre", "Jazz")]), "a c d", "all genres count")
        compare(ids(shelf, [pick("mood", "calm")]), "b")
        compare(ids(shelf, [pick("type", "EP")]), "a")
        compare(ids(shelf, [pick("type", "Compilation")]), "d")
        compare(ids(shelf, [pick("label", "Kompakt")]), "a")
        compare(ids(shelf, [pick("heard", "never")]), "a b c")
        compare(ids(shelf, [pick("heard", "old")]), "e")
        compare(ids(shelf, [pick("heard", "month")]), "d")
        compare(ids(shelf, [pick("starred", true)]), "c")
        compare(ids(shelf, [pick("rating", 2)]), "c d", "at least")
        compare(ids(shelf, [pick("rating", 3)]), "c")
    }

    // A kind's own picks do not narrow its counts, the other kinds do; nothing at 0.
    function test_counts_respect_the_other_kinds() {
        compare(counts(shelf, [pick("genre", "Jazz")], "genre"), "Folk:1 Jazz:3 Soul:1 Techno:1")
        compare(counts(shelf, [pick("genre", "Jazz")], "decade"), "2020:2 1990:1")
        compare(counts(shelf, [pick("genre", "Jazz"), pick("decade", 2020)], "genre"), "Jazz:2 Techno:1")
        compare(counts(shelf, [pick("genre", "Jazz"), pick("decade", 2020)], "decade"), "2020:2 1990:1")
        compare(counts(shelf, [pick("genre", "Jazz"), pick("decade", 2020)], "label"), "")
    }

    function test_a_kind_without_data_is_not_offered() {
        var bare = [album("a", { genre: "", year: null }), album("b", { genre: "", year: null })]
        compare(Filter.sections(Filter.prepare(bare)).map(function (s) { return s.id }), [])
        compare(Filter.sections(Filter.prepare(shelf)).map(function (s) { return s.id }),
                ["decade", "genre", "mood", "type", "label", "heard", "marks"])
        var starred = [album("a", { genre: "", year: null, starred: true })]
        compare(Filter.sections(Filter.prepare(starred)).map(function (s) { return s.id }), ["marks"])
    }

    function test_a_pick_is_toggled() {
        var picks = Filter.toggle([], "genre", "Jazz")
        picks = Filter.toggle(picks, "genre", "Soul")
        compare(picks.length, 2)
        picks = Filter.toggle(picks, "genre", "Jazz")
        compare(picks.map(function (p) { return p.value }), ["Soul"])
        // "At least" has one value.
        picks = Filter.toggle(Filter.toggle(picks, "rating", 2), "rating", 4)
        compare(picks.map(function (p) { return p.value }), ["Soul", 4])
    }

    function test_two_sort_keys() {
        var list = [album("1", { artist: "Zoe", year: 1990 }), album("2", { artist: "Ärger", year: 2005 }),
                    album("3", { artist: "abba", year: 1980 }), album("4", { artist: "Zoe", year: 1970 }),
                    album("5", { artist: "Zoe", year: null }), album("6", { artist: "The Beat", year: 2000 })]
        compare(ids(list, [], [by("artist"), by("year")]), "3 2 6 4 1 5")
        compare(ids(list, [], [by("artist", true), by("year", true)]), "1 4 5 6 2 3")
        compare(ids(list, [], [by("year"), by("artist")]), "4 3 1 6 2 5")
        compare(ids(list, [], [by("year", true), by("artist")]), "2 6 1 3 4 5", "unknown stays last")
    }

    // What ties in both keys stays in the library's order.
    function test_the_sort_is_stable() {
        var list = []
        for (var i = 0; i < 40; i++) {
            list.push(album("x" + i, { name: "Same", year: 2000 }))
        }
        compare(ids(list, []), list.map(function (one) { return one.id }).join(" "))
    }

    function test_plays_heard_and_rating() {
        var list = [album("a", { plays: 1, lastDays: 100, rating: 0 }), album("b", { plays: 9, lastDays: null, rating: 5 }),
                    album("c", { plays: 3, lastDays: 1, rating: 2 })]
        compare(ids(list, [], [by("plays", true), by("name")]), "b c a")
        compare(ids(list, [], [by("heard", true), by("name")]), "c a b")
        compare(ids(list, [], [by("heard"), by("name")]), "a c b")
        compare(ids(list, [], [by("rating", true), by("name")]), "b c a")
    }

    function test_a_name_is_suggested_from_the_values() {
        compare(Filter.suggest([pick("decade", 2020), pick("label", "Kompakt"), pick("type", "EP")]),
                Lang.t("2020er, Kompakt, EP", "2020s, Kompakt, EP"))
        var long = Filter.suggest([pick("genre", "A very long genre name indeed"), pick("genre", "Another long one")])
        verify(long.length <= 40, long)
    }

    function test_kept_filters_are_written_and_read() {
        var one = { name: "Mine", picks: [pick("decade", 2020)], order: [by("artist"), by("year", true)] }
        var list = Filter.keep([], one)
        compare(Filter.parse(Filter.serialize(list)), list)
        // The same name takes its place.
        var other = { name: "Mine", picks: [pick("genre", "Jazz")], order: one.order }
        compare(Filter.keep(list, other), [other])
    }

    function test_at_most_24_are_kept() {
        var list = []
        for (var i = 0; i < 30; i++) {
            list = Filter.keep(list, { name: "n" + i, picks: [pick("genre", "Jazz")], order: Filter.defaultOrder() })
        }
        compare(list.length, 24)
        compare(Filter.parse(JSON.stringify(list.concat(list))).length, 24)
    }

    function test_a_broken_setting_keeps_nothing_data() {
        return ["", "{", "null", "3", "{\"a\":1}", "[null, 1, \"x\"]", "[{\"name\":\"x\"}]",
                "[{\"name\":\"x\",\"picks\":[{\"kind\":\"nope\",\"value\":1}]}]"]
            .map(function (text) { return { tag: text || "empty", text: text } })
    }

    function test_a_broken_setting_keeps_nothing(data) {
        compare(Filter.parse(data.text), [])
    }

    function test_a_kept_filter_without_order_takes_the_usual() {
        var read = Filter.parse("[{\"name\":\"x\",\"picks\":[{\"kind\":\"genre\",\"value\":\"Jazz\"}],\"order\":7}]")
        compare(read[0].order, Filter.defaultOrder())
    }

    function test_five_thousand_albums_are_quick() {
        var list = []
        for (var i = 0; i < 5000; i++) {
            list.push(album("al" + i, { name: "Album " + (i * 7919 % 5000), artist: "Artist " + (i * 31 % 700),
                                        year: 1950 + i % 75, genre: "G" + i % 40, moods: ["m" + i % 9],
                                        labels: ["L" + i % 200], plays: i % 13 }))
        }
        var library = Filter.prepare(list)
        var order = Filter.defaultOrder()
        // The first change ranks the keys, later ones only compare numbers.
        var began = Date.now()
        Filter.view(library, [], order)
        console.log("first view of 5000 albums: " + (Date.now() - began) + " ms")
        var picks = [pick("genre", "G1"), pick("genre", "G2"), pick("mood", "m3")]
        began = Date.now()
        for (var run = 0; run < 10; run++) {
            Filter.view(library, run % 2 ? picks : [], order)
        }
        var each = (Date.now() - began) / 10
        console.log("a change on 5000 albums: " + each + " ms")
        verify(each < 200, each + " ms")
    }
}
