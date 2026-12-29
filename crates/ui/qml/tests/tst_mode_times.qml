import QtQuick
import QtTest
import "data.js" as Data
import "../modes/block.js" as Block

// The times the modes show: minutes and seconds as the player writes them, hours too, and
// there is room for them on a narrow page.
Item {
    id: root
    width: 900
    height: 700

    // Narrower than any window klang has.
    readonly property int narrow: 384

    ModeCase {
        name: "ModeTimes"
        host: root

        function init() {
            Block.remember(null)
        }

        // The visible item whose `text` contains `part`.
        function texted(item, part) {
            for (var i = 0; i < item.children.length; i++) {
                var child = item.children[i]
                if (!child.visible) {
                    continue
                }
                if (typeof child.text === "string" && child.text.indexOf(part) >= 0) {
                    return child
                }
                var found = texted(child, part)
                if (found) {
                    return found
                }
            }
            return null
        }
        // It is there, whole, inside the page.
        function fits(page, part) {
            var item = null
            tryVerify(function () { item = texted(page.contentItem, part); return item !== null }, 1000, part + " is not shown")
            tryVerify(function () {
                var at = item.mapToItem(page, 0, 0)
                return at.x >= 0 && at.x + item.width <= page.width && item.truncated !== true
                    && item.width >= Math.floor(item.implicitWidth)
            }, 1000, part + " does not fit")
        }

        // Songs of these many seconds.
        function timed(durations) {
            return durations.map(function (d, i) {
                return { id: "s" + i, title: "Song " + i, artist: "X", albumId: "a", duration: d, energy: 0.5, valence: 0.5 }
            })
        }

        function lengths_data() {
            return [{ tag: "minutes", seconds: 248, shown: "4:08" }, { tag: "over an hour", seconds: 4500, shown: "1:15:00" },
                    { tag: "a fraction", seconds: 59.6, shown: "0:59" }]
        }

        function test_block_data() { return lengths_data() }
        function test_block(row) {
            var m = open("Block", {}, { width: root.narrow, height: root.height })
            var album = { id: "a", name: "A", artist: "X", year: 2001, lastDays: 2, cover: "c", duration: row.seconds, songs: [] }
            m.app.albums = JSON.stringify([album])
            m.app.end("albums", "ok", "")
            tryVerify(function () { return findChild(m.page, "window-a") !== null })
            waitForRendering(m.page)
            mouseClick(findChild(m.page, "window-a"))
            album.songs = timed([row.seconds])
            m.app.shelf = JSON.stringify([album])
            m.app.end("album", "ok", "")
            fits(m.page, row.shown)
        }

        function test_deck_data() { return lengths_data() }
        function test_deck(row) {
            var m = open("Deck", {}, { width: 800 })
            m.app.status = JSON.stringify({ song: timed([row.seconds])[0], position: row.seconds, length: row.seconds })
            fits(m.page, row.shown + " / " + row.shown)
        }

        function test_die_eine_data() { return lengths_data() }
        function test_die_eine(row) {
            var m = open("DieEine", {}, { width: root.narrow })
            m.app.shelf = JSON.stringify([{ id: "a", name: "A", artist: "X", year: 2001, genre: "G", songs: timed([row.seconds]) }])
            m.app.end("shelf", "ok", "")
            fits(m.page, row.shown)
        }

        function test_fahrzeit_data() {
            return [{ tag: "ten minutes", minutes: 10, total: "10:00" }, { tag: "over an hour", minutes: 90, total: "1:30:00" }]
        }
        function test_fahrzeit(row) {
            var m = open("Fahrzeit", {}, { width: root.narrow })
            m.page.minutes = row.minutes
            m.app.catalog = Data.songs("f", 30, 200)
            m.app.end("catalog", "ok", "")
            verify(m.page.plan.length > 0)
            m.page.go()
            m.app.status = JSON.stringify({ song: { id: "f0" }, position: 59.7 })
            // The time counted is the clock's.
            m.page.startedAt -= 59.7
            m.page.watch()
            fits(m.page, "0:59 / " + row.total)
        }

        function test_webstuhl() {
            var m = open("Webstuhl")
            m.app.catalog = Data.songs("w", 8)
            m.app.end("catalog", "ok", "")
            fits(m.page, "0:44")
        }
    }
}
