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
            return ["Atemzug", "Lauschen", "Pendel", "Funkpeilung", "Fahrzeit", "Webstuhl", "Geiger"]
                .map(function (file) { return { tag: file } })
        }
        function test_text_keeps_the_margin(data) {
            var m = open(data.tag)
            m.page.width = 1100
            m.page.height = 760
            m.app.catalog = Data.songs("a", 40)
            m.app.end("catalog", "ok", "")
            waitForRendering(m.page)
            verify(m.page.margin > 0, "no margin")
            compare(crowding(m.page, m.page, []), [])
        }
    }
}
