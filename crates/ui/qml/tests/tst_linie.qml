import QtQuick
import QtTest
import "../modes/linie.js" as Line

// The maths of the mode "Linie": a queue as stops with times and places.
Item {
    id: root

    TestCase {
        name: "LinieMaths"

        // Keys 1.., each `d` s long.
        function entries(n, d) {
            var out = []
            for (var i = 1; i <= n; i++) {
                out.push({ key: i, broken: false, next: false,
                           song: { id: "s" + i, title: "T" + i, artist: "A", duration: d || 200 } })
            }
            return out
        }
        function keys(list) { return list.map(function (s) { return s.key }).join(" ") }
        function starts(list) { return list.map(function (s) { return s.start }).join(" ") }

        function test_stops_keep_two_passed_and_count_from_the_song_playing() {
            var list = Line.stops(entries(7), 4, 200)
            compare(keys(list), "2 3 4 5 6 7")
            compare(starts(list), "-400 -200 0 200 400 600")
            compare(list[2].state, "now")
            compare(Line.endOf(list), 800)
        }

        function test_times_are_now_plus_the_rest() {
            var now = new Date(2026, 0, 1, 3, 0, 0).getTime() / 1000
            compare(Line.hhmm(Line.when(200, 50, now)), "03:02")
            compare(Line.hhmm(Line.when(800, 50, now)), "03:12")
        }

        function test_a_broken_song_takes_no_time() {
            var list = entries(3)
            list[1].broken = true
            compare(starts(Line.stops(list, 1, 200)), "0 200 200")
        }

        function test_distance_is_duration_but_never_closer_than_a_label() {
            var list = entries(3)
            list[1].song.duration = 30
            list[2].song.duration = 400
            var plan = Line.layout(Line.stops(list, 1, 200), 630, 46)
            compare(plan.xs[1], 200)
            compare(plan.xs[2], 246)
            compare(plan.end, 646)
            compare(Line.xOf(plan, 100), 100)
            compare(Line.timeOf(plan, 100), 100)
            compare(Line.xOf(plan, plan.endT + 30), plan.end + 30)
        }

        function test_a_terminus_takes_off_what_begins_beyond_it() {
            var list = Line.stops(entries(6), 3, 200)
            compare(Line.beyond(list, 400).join(" "), "5 6")
            compare(Line.beyond(list, 450).join(" "), "6")
            compare(Line.beyond(list, 800).join(" "), "")
            // The song playing and those passed stay.
            compare(Line.beyond(list, -500).join(" "), "4 5 6")
        }

        function test_songs_join_until_the_new_time_is_reached() {
            var found = [{ id: "a", duration: 100 }, { id: "b", duration: 100 }, { id: "c", duration: 100 }]
            compare(Line.extension(found, 600, 750).join(" "), "a b")
            compare(Line.extension(found, 600, 600).join(" "), "")
        }

        function test_a_drop_goes_in_front_of_the_next_stop_to_come() {
            var list = Line.stops(entries(6), 3, 200)
            var xs = list.map(function (s, i) { return i * 100 })
            compare(Line.dropBefore(list, xs, 6, 250), 4)
            compare(Line.dropBefore(list, xs, 4, 450), 6)
            compare(Line.dropBefore(list, xs, 4, 900), -1)
            // Behind the train: right in front of the songs to come.
            compare(Line.dropBefore(list, xs, 6, 0), 4)
            // Where it already is.
            compare(Line.dropBefore(list, xs, 4, 310), undefined)
            // A passed stop (x 100) moves only when dropped ahead of the train (x 230).
            compare(Line.dropBefore(list, xs, 2, 105, 230), undefined)
            compare(Line.dropBefore(list, xs, 2, 210, 230), undefined)
            compare(Line.dropBefore(list, xs, 2, 250, 230), 4)
            compare(Line.stepBefore(list, 5, -1), 4)
            compare(Line.stepBefore(list, 4, 1), 6)
            compare(Line.stepBefore(list, 4, -1), undefined)
            compare(Line.stepBefore(list, 6, 1), undefined)
        }

        function test_the_anchor_is_the_last_known_song() {
            var catalog = [{ id: "s2", valence: 0.2, energy: 0.3, bpm: 90 }]
            compare(Line.anchor(entries(3), catalog).energy, 0.3)
            compare(Line.anchor(entries(1), catalog).energy, 0.5)
        }
    }
}
