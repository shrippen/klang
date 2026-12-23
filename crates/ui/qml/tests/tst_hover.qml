import QtQuick
import QtTest
import QtQuick.Controls as QQC2

// Pointing at a label over something that reacts to the pointer. Plasma's Label has a hover
// handler of its own, which takes the pointer from the siblings below it.
Item {
    id: root
    width: 900
    height: 700

    function songs(list) {
        return JSON.stringify(list.map(function (s, i) {
            return Object.assign({ id: "c" + i, title: "Title " + i, artist: "X", album: "Al", albumId: "al",
                                   energy: 0.5, valence: 0.5, bpm: 100, duration: 200, year: 2000, plays: 1 }, s)
        }))
    }

    component Pointing: ModeCase {
        host: root

        // The first item below `item` that `wanted` accepts.
        function find(item, wanted) {
            for (var i = 0; i < item.children.length; i++) {
                var kid = item.children[i]
                if (wanted(kid)) {
                    return kid
                }
                var found = find(kid, wanted)
                if (found) {
                    return found
                }
            }
            return null
        }

        function written(item, text) {
            var found = find(item, function (i) { return i.text === text && i.popup === undefined })
            verify(found, text)
            return found
        }

        function tipOf(item, part) {
            var found = find(item, function (i) { return i.shown !== undefined && typeof i.text === "string" && i.text.indexOf(part) >= 0 })
            verify(found, part)
            return found
        }

        // Rests the pointer on the page at (x, y) of `item`, coming from a corner.
        function point(page, item, x, y) {
            var at = item.mapToItem(page, x, y)
            mouseMove(page, 1, page.height - 1)
            wait(50)
            mouseMove(page, at.x, at.y)
            wait(50)
        }

        function loaded(file, list, props) {
            var m = open(file, props)
            m.app.catalog = root.songs(list)
            m.app.end("catalog", "ok", "")
            waitForRendering(m.page)
            return m
        }
    }

    Pointing {
        name: "HoverWetter"

        function test_song_under_an_axis_word() {
            var m = loaded("Wetter", [{ energy: 0.92, valence: 0.5 }])
            var word = written(m.page, m.page.t("Sturm", "Storm"))
            point(m.page, word, word.width / 2, 2)
            verify(m.page.pointed)
            compare(m.page.pointed.id, "c0")
        }
    }

    Pointing {
        name: "HoverLauschen"

        function test_tip_of_a_song_in_the_room() {
            var m = open("Lauschen")
            m.app.catalog = root.songs([{}, { energy: 0.2 }, { energy: 0.8 }])
            m.app.end("catalog", "ok", "")
            waitForRendering(m.page)
            var title = written(m.page, "Title 1")
            var spot = title.parent
            // Its dot stands at the item's own origin.
            point(m.page, spot, 0, 0)
            tryVerify(function () { return spot.QQC2.ToolTip.visible })
        }
    }

    Pointing {
        name: "HoverPuls"

        // In a small window the key lies over the songs' dots.
        function test_song_under_the_key() {
            var many = []
            for (var i = 0; i < 400; i++) {
                many.push({ bpm: 60 + i * 0.3 })
            }
            var m = loaded("Puls", many)
            m.page.width = 440
            m.page.height = 420
            waitForRendering(m.page)
            var key = written(m.page, m.page.t("Welle: ein Schlag, gehört oder getippt", "Wave: one beat, heard or tapped"))
            var under = null
            for (var x = 2; x < key.width && !under; x += 4) {
                var at = key.mapToItem(m.page, x, key.height / 2)
                under = m.page.songAt(at.x, at.y) ? x : null
            }
            verify(under, "a song under the key")
            point(m.page, key, under, key.height / 2)
            verify(m.page.pointed)
        }
    }

    Pointing {
        name: "HoverSternbild"

        function test_tip_on_a_kept_name() {
            var m = loaded("Sternbild", [{}, { energy: 0.2 }])
            m.page.kept = [{ name: { de: "Wal", en: "Whale" }, ids: ["c0", "c1"], p: [[0.1, 0.1], [0.9, 0.9]] }]
            waitForRendering(m.page)
            var name = written(m.page, m.page.t("Wal", "Whale"))
            var tip = tipOf(m.page, m.page.t("Wal", "Whale"))
            point(m.page, name, name.width / 2, name.height / 2)
            tryVerify(function () { return tip.shown })
        }
    }

    Pointing {
        name: "HoverEcholot"

        function echolot(list) {
            var m = open("Echolot")
            m.app.catalog = root.songs(list)
            m.app.end("history", "empty", "")
            m.app.end("catalog", "ok", "")
            waitForRendering(m.page)
            return m
        }

        // Song b's title lies over song a's dot.
        function test_tip_of_a_dot_under_another_title() {
            var m = echolot([{}, {}])
            var sonar = find(m.page, function (i) { return i.dotAt !== undefined })
            var b = { id: "b", title: "Beta song", artist: "X", year: 2000, x: 0, y: 0, z: 0 }
            var a = { id: "a", title: "Alpha song", artist: "X", year: 2000, x: 0, y: (m.page.dotPx + 7) / sonar.k, z: 0 }
            m.page.echoes = { a: { held: true, at: 0 }, b: { held: true, at: 0 } }
            m.page.songs = [a, b]
            waitForRendering(m.page)
            var tip = tipOf(m.page, "Alpha song")
            var dot = sonar.dotAt(a)
            var title = written(m.page, "Beta song")
            var over = title.mapFromItem(sonar, dot.x, dot.y)
            verify(title.contains(over), "the title covers the dot")
            point(m.page, sonar, dot.x, dot.y)
            tryVerify(function () { return tip.shown })
        }

        // A far song straight ahead lies under "Ahead".
        function test_tip_of_a_dot_under_ahead() {
            var m = echolot([{}, {}])
            var sonar = find(m.page, function (i) { return i.dotAt !== undefined })
            var ahead = written(m.page, m.page.t("Vorn", "Ahead"))
            var y = ahead.mapToItem(sonar, 0, ahead.height / 2).y
            var far = { id: "f", title: "Far song", artist: "X", year: 2000, x: 0, y: (sonar.cy - y) / sonar.k, z: 0 }
            m.page.echoes = { f: { held: true, at: 0 } }
            m.page.songs = [far]
            waitForRendering(m.page)
            var tip = tipOf(m.page, "Far song")
            point(m.page, sonar, sonar.cx, y)
            tryVerify(function () { return tip.shown })
        }
    }

    Pointing {
        name: "HoverSchaerfe"

        // The near sharp song's title lies over the far blurred disc.
        function test_tip_of_a_disc_under_a_title() {
            var m = loaded("Schaerfe", [{}, { energy: 0.6 }])
            m.page.focusAt = 0.65
            m.page.aperture = 0.05
            m.page.lineup = [{ id: "n", title: "Near song", artist: "X", side: 0, depth: 0.65, hue: 0.1 },
                             { id: "f", title: "Far song", artist: "X", side: 0, depth: 0.7, hue: 0.5 }]
            waitForRendering(m.page)
            var far = tipOf(m.page, "Far song").parent
            var title = written(m.page, "Near song")
            var at = title.mapToItem(far, title.width / 2, 3)
            verify(far.contains(at), "the title covers the disc")
            point(m.page, far, at.x, at.y)
            tryVerify(function () { return tipOf(m.page, "Far song").shown })
        }
    }

    Pointing {
        name: "HoverWarp"

        // Two rings on a page `width` wide; `pick` names a label that lies on ring A.
        function check(width, pick) {
            var m = loaded("Warp", [{}, {}, {}])
            m.page.stops = [{ id: "a", title: "A song", artist: "X", bpm: 100, duration: 200 },
                            { id: "b", title: "B song", artist: "X", bpm: 100, duration: 200 }]
            // The rings reach the route list only on a narrow page.
            m.page.width = width
            waitForRendering(m.page)
            var ring = tipOf(m.page, "A song, X").parent
            var label = pick(m.page)
            verify(label.visible)
            var at = label.mapToItem(ring, label.width - 2, label.height / 2)
            verify(ring.contains(at), "the label covers the ring: " + at)
            point(m.page, ring, at.x, at.y)
            // The topmost ring at the point answers.
            tryVerify(function () { return tipOf(m.page, "A song, X").shown || tipOf(m.page, "B song, X").shown })
        }

        function test_tip_of_a_ring_under_the_next_title() {
            check(800, function (page) { return written(tipOf(page, "B song, X").parent, "2 · B song") })
        }

        function test_tip_of_a_ring_under_the_route_list() {
            check(500, function (page) {
                var row = find(page, function (i) { return i.text === "2 · B song" && i.parent.view === undefined })
                verify(row)
                return row
            })
        }
    }
}
