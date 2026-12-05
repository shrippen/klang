import QtQuick
import QtTest

// Haut: the hover tip of a zone names the band's level, not the level plus the hover boost.
Item {
    id: root
    width: 900
    height: 700

    ModeCase {
        name: "Haut"
        host: root

        // The texts of the hover tips under `item` (they are not visible, so Probe skips them).
        function tipsOf(item, found) {
            for (var i = 0; i < item.data.length; i++) {
                var kid = item.data[i]
                if (kid && kid.popup !== undefined && typeof kid.text === "string") {
                    found.push(kid.text)
                }
                if (kid && kid.children !== undefined) {
                    tipsOf(kid, found)
                }
            }
            return found
        }

        function test_tip_without_boost() {
            var m = open("Haut")
            m.page.lowNow = 0.4
            m.page.touched = 0
            var level = Math.round(0.4 * 100) + " %"
            var tips = tipsOf(m.page, []).filter(function (s) {
                return s.indexOf(m.page.bands[0].band + " ") >= 0
            })
            verify(tips.length > 0, "no tip or meter text found")
            tips.forEach(function (s) {
                verify(s.indexOf(level) >= 0, "shows '" + s + "', not " + level)
            })
        }
    }
}
