import QtQuick
import QtTest
import "data.js" as Data

// The modes' one margin: no text stands closer to the window's edge than `ModePage.margin`.
Item {
    id: root
    width: 900
    height: 700

    ModeCase {
        name: "Margin"
        host: root

        // The visible texts under `item` that come too close to an edge of `page`.
        function crowding(page, item, found) {
            if (!item.visible || item.objectName === "modeBar") {
                return found
            }
            if (typeof item.text === "string" && item.text !== "" && item.contentWidth !== undefined) {
                var at = item.mapToItem(page, 0, 0)
                var least = page.margin - 0.5
                if (at.x < least || at.y < least || at.x + item.width > page.width - least || at.y + item.height > page.height - least) {
                    found.push(item.text + " @ " + Math.round(at.x) + "," + Math.round(at.y) + " "
                        + Math.round(item.width) + "x" + Math.round(item.height))
                }
            }
            for (var i = 0; i < item.children.length; i++) {
                crowding(page, item.children[i], found)
            }
            return found
        }

        function test_text_keeps_the_margin_data() {
            var wide = ["Atemzug", "Lauschen", "Pendel", "Funkpeilung", "Fahrzeit", "Webstuhl", "Geiger", "Dirigent"]
                .map(function (file) { return { tag: file, file: file, width: 1100 } })
            var narrow = ["Lauschen", "Dirigent"]
                .map(function (file) { return { tag: file + ", narrow", file: file, width: 420 } })
            return wide.concat(narrow)
        }
        function test_text_keeps_the_margin(data) {
            var m = open(data.file)
            m.page.width = data.width
            m.page.height = 760
            m.app.catalog = Data.songs("a", 40)
            m.app.end("catalog", "ok", "")
            waitForRendering(m.page)
            verify(m.page.margin > 0, "no margin")
            compare(crowding(m.page, m.page, []), [])
        }

        function label(item, text) {
            if (item.text === text && item.contentWidth !== undefined) {
                return item
            }
            for (var i = 0; i < item.children.length; i++) {
                var found = label(item.children[i], text)
                if (found) {
                    return found
                }
            }
            return null
        }

        function test_sonar_labels_lie_beside_the_outer_ring_data() { return [{ tag: "wide", width: 1100 }, { tag: "narrow", width: 420 }] }
        function test_sonar_labels_lie_beside_the_outer_ring(data) {
            var m = open("Echolot")
            m.page.width = data.width
            m.page.height = 760
            m.app.catalog = Data.songs("a", 40)
            m.app.end("catalog", "ok", "")
            waitForRendering(m.page)
            var ahead = label(m.page, m.page.t("Vorn", "Ahead"))
            var ring = ahead.parent.cy - m.page.farM * ahead.parent.k
            verify(ahead.y + ahead.height <= ring, (ahead.y + ahead.height) + " over " + ring)
            var far = label(m.page, "15 m")
            verify(far.mapToItem(m.page, far.width, 0).x <= m.page.width, "15 m is cut")
        }

        // Clouds near each other: the nearer one keeps its title.
        function test_weather_titles_do_not_overlap() {
            var m = open("Wetter")
            m.page.width = 420
            m.page.height = 760
            var songs = JSON.parse(Data.songs("a", 6))
            songs.forEach(function (s, i) {
                s.energy = 0.5 + i * 0.004
                s.valence = 0.5 + i * 0.01
            })
            m.app.catalog = JSON.stringify(songs)
            m.app.end("catalog", "ok", "")
            tryVerify(function () { return m.page.songs.length > 0 })
            m.page.valence = 0.5
            m.page.energy = 0.5
            waitForRendering(m.page)
            var shown = []
            m.page.songs.forEach(function (song) {
                var title = label(m.page, song.title)
                if (title && title.visible) {
                    var at = title.mapToItem(m.page, title.width / 2, 0)
                    shown.push({ text: song.title, l: at.x - title.contentWidth / 2, r: at.x + title.contentWidth / 2, t: at.y, b: at.y + title.height })
                }
            })
            verify(shown.length > 0)
            shown.forEach(function (a, i) {
                shown.slice(i + 1).forEach(function (b) {
                    verify(a.r <= b.l || b.r <= a.l || a.b <= b.t || b.b <= a.t, a.text + " on " + b.text)
                })
            })
        }
    }
}
