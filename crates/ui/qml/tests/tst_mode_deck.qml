import QtQuick
import QtTest
import "data.js" as Data

// Deck: the terminal says why and keeps its output bounded. (issue #46)
Item {
    id: root
    width: 900
    height: 700

    readonly property string why: "server away"

    // The ListView of a page (the one with positionViewAtEnd).
    function listOf(item) {
        for (var i = 0; i < item.data.length; i++) {
            var kid = item.data[i]
            if (kid && kid.positionViewAtEnd !== undefined) {
                return kid
            }
            if (kid && kid.data !== undefined) {
                var found = listOf(kid)
                if (found) {
                    return found
                }
            }
        }
        return null
    }

    ModeCase {
        name: "Deck"
        host: root

        // Without a player the catalog load reports its failure: `ls` names it, never "still loading".
        function test_ls_says_why_when_no_player_opened() {
            var m = open("Deck", { ready: false })
            m.app.end("catalog", "failed", root.why)
            m.page.run("ls")
            var view = listOf(m.page)
            verify(view)
            compare(view.model.get(view.model.count - 1).text, root.why)
        }

        // The old fault: `maxLines` was declared and unused, the output grew without bound.
        function test_output_is_bounded() {
            var m = open("Deck")
            m.app.catalog = Data.songs("c", 3)
            m.app.end("catalog", "ok", "")
            for (var i = 0; i < m.page.maxLines + 50; i++) {
                m.page.say("dim", "line " + i)
            }
            var view = listOf(m.page)
            compare(view.model.count, m.page.maxLines)
            compare(view.model.get(view.model.count - 1).text, "line " + (m.page.maxLines + 49))
        }
    }
}
