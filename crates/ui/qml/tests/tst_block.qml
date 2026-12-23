import QtQuick
import QtTest
import "../modes/block.js" as Block

// The maths of the mode "Block": albums as windows of a house.
Item {
    id: root

    TestCase {
        name: "BlockMaths"

        function album(id, year, lastDays, artist) {
            return { id: id, name: "N " + id, artist: artist || "A " + id, year: year, lastDays: lastDays }
        }
        function many(n) {
            var out = []
            for (var i = 0; i < n; i++) {
                out.push(album("a" + i, 1970 + i % 55, i % 400))
            }
            return out
        }
        function ids(list) { return list.map(function (a) { return a.id }).join(" ") }
        function taken(storey) { return storey.places.filter(function (p) { return p !== null }) }

        function test_a_floor_per_decade_newest_on_top_no_year_in_the_attic() {
            var list = Block.floors([album("x", 1981), album("y", 2024), album("z", null), album("w", 1989), album("v", 0)])
            compare(list.map(function (f) { return f.decade }).join(" "), "-1 2020 1980")
            compare(ids(list[2].albums), "x w")
            compare(list[0].albums.length, 2)
        }

        // A reissue lives where the record was made.
        function test_the_first_release_counts() {
            var one = album("x", 2016)
            one.originalYear = 1998
            compare(Block.floors([one])[0].decade, 1990)
        }

        function test_storeys_hold_every_album_once_among_empty_flats() {
            var floors = Block.floors(many(300))
            var storeys = Block.storeys(floors, 9)
            var seen = {}
            storeys.forEach(function (s) {
                compare(s.places.length, 9)
                verify(taken(s).length <= Block.capacity(9))
                taken(s).forEach(function (a) {
                    verify(!seen[a.id], a.id)
                    seen[a.id] = true
                })
            })
            compare(Object.keys(seen).length, 300)
            // One sign per decade, on its first storey.
            compare(storeys.filter(function (s) { return s.sign }).length, floors.length)
        }

        function test_empty_flats_stay_where_they_are() {
            var a = Block.storeys(Block.floors(many(20)), 8)
            var b = Block.storeys(Block.floors(many(20)), 8)
            var shape = function (list) {
                return list.map(function (s) { return s.places.map(function (p) { return p ? "x" : "." }).join("") }).join("/")
            }
            compare(shape(a), shape(b))
            var kinds = {}
            for (var i = 0; i < 200; i++) {
                kinds[Block.flatKind(Block.hash(3, i, i % 7))] = true
            }
            verify(Object.keys(kinds).length >= 4, Object.keys(kinds).join(" "))
        }

        function test_windows_are_never_smaller_than_44() {
            var floors = Block.floors(many(300))
            var sizes = [[300, 200, 40], [460, 500, 40], [760, 500, 70], [1240, 800, 70]]
            sizes.forEach(function (size) {
                var fit = Block.fit(floors, size[0], size[1], size[2])
                verify(fit.cell * Block.GLASS >= 44, size + ": " + fit.cell)
                verify(Block.houseWidth(fit, size[2]) <= Math.max(size[0], 300), size + ": " + Block.houseWidth(fit, size[2]))
            })
        }

        // A small collection stands whole, from the roof to the door.
        function test_a_small_house_fits_the_height() {
            var floors = Block.floors(many(18))
            var fit = Block.fit(floors, 1200, 860, 70)
            verify(Block.houseHeight(floors, fit) <= 860, Block.houseHeight(floors, fit))
        }

        // Six storeys still stand whole in a window 1100 x 760.
        function test_the_house_shrinks_before_it_scrolls() {
            var floors = Block.floors([1975, 1985, 1995, 2005, 2015, 2025].map(function (y) { return album("y" + y, y, 1) }))
            var fit = Block.fit(floors, 724, 728, 72)
            verify(Block.houseHeight(floors, fit) <= 728, Block.houseHeight(floors, fit))
        }

        function test_brightness_by_when_it_was_last_heard() {
            compare(Block.light(0), 1)
            verify(Block.light(10) > Block.light(100))
            verify(Block.light(100) > Block.light(300))
            compare(Block.light(500), 0)
            compare(Block.light(null), 0)
            compare(Block.light(undefined), 0)
        }

        function test_how_long_ago() {
            compare(Block.ago(null).unit, "never")
            compare(Block.ago(0).unit, "today")
            compare(Block.ago(1).unit, "yesterday")
            compare(Block.ago(5).unit, "days")
            compare(Block.ago(21).unit, "weeks")
            compare(Block.ago(21).n, 3)
            compare(Block.ago(92).unit, "months")
            compare(Block.ago(92).n, 3)
            compare(Block.ago(800).unit, "years")
            compare(Block.ago(800).n, 2)
        }

        function test_the_time_left_counts_the_songs_still_to_come() {
            var entries = [1, 2, 3].map(function (k) { return { key: k, broken: false, song: { id: "s" + k, duration: 200 } } })
            compare(Block.left(entries, 2, 50, 210), 160 + 200)
            entries[2].broken = true
            compare(Block.left(entries, 2, 50, 0), 150)
        }

        function test_walking_the_windows() {
            var p = function (id) { return { id: id } }
            var storeys = [
                { places: [null, p("a"), null, p("b")] },
                { places: [p("c"), null, p("d"), null] }
            ]
            var at = Block.find(storeys, "a")
            compare(at.row + " " + at.col, "0 1")
            var go = function (id, dir) { return Block.walk(storeys, id, dir) }
            compare(go("a", "right"), "b")
            compare(go("b", "right"), "c")
            compare(go("c", "left"), "b")
            compare(go("a", "left"), "a")
            compare(go("a", "down"), "c")
            compare(go("b", "down"), "d")
            compare(go("d", "up"), "a")
            compare(go("a", "up"), "a")
            compare(go("a", "end"), "b")
            compare(go("d", "home"), "c")
            compare(go("gone", "right"), "a")
        }

        function test_somewhere_dark_is_long_unheard() {
            var list = [album("new", 2000, 2), album("old", 2000, 400), album("never", 2000, null), album("mid", 2000, 40)]
            compare(Block.somewhereDark(list, "", 0).id, "old")
            compare(Block.somewhereDark(list, "", 0.99).id, "never")
            compare(Block.somewhereDark(list, "old", 0).id, "never")
            // Nothing dark: the longest unheard third.
            var fresh = [album("a", 2000, 1), album("b", 2000, 9), album("c", 2000, 3)]
            compare(Block.somewhereDark(fresh, "", 0.5).id, "b")
            compare(Block.somewhereDark([], "", 0.5), null)
        }
    }
}
