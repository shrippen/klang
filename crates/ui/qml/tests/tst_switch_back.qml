import QtQuick

// The other ways between the pages: to the settings and back, Esc, the keys.
Item {
    id: root
    width: 100
    height: 100

    ShellCase {
        name: "SwitchBack"
        host: root

        function test_settings_lead_back_into_the_same_mode_data() {
            return [{ tag: "back button" }, { tag: "escape" }]
        }
        function test_settings_lead_back_into_the_same_mode(data) {
            var t = start("bonsai")
            arrive(t, "bonsai")
            var mode = page(t)
            tryVerify(function () { return part(t, "barStrip").y === 0 })
            mouseClick(part(t, "barSettings"))
            settings(t)
            if (data.tag === "escape") {
                keyClick(Qt.Key_Escape)
            } else {
                mouseClick(findChild(page(t), "goBack"))
            }
            tryVerify(function () { return page(t) === mode }, 2000)
            tryCompare(mode, "isCurrentPage", true)
            compare(t.window.mode, "bonsai")
        }

        function test_settings_lead_back_into_the_player() {
            var t = start("jetzt")
            arrive(t, "jetzt")
            var player = page(t)
            mouseClick(findChild(player, "sideGear"))
            settings(t)
            keyClick(Qt.Key_Escape)
            tryVerify(function () { return page(t) === player })
        }

        // #256: the page row's own Back key must not make the player's ambiguous.
        function test_back_leads_out_of_an_album() {
            var t = start("jetzt", { width: 460 })
            arrive(t, "jetzt")
            var player = page(t)
            player.tab = 2
            var pages = null
            tryVerify(function () { pages = findChild(player, "pages"); return pages !== null && pages.visible && pages.width > 0 })
            pages.parent.openAlbum("al0")
            tryCompare(pages, "depth", 2)
            tryCompare(pages, "busy", false)
            keyClick(Qt.Key_Left, Qt.AltModifier)
            tryCompare(pages, "depth", 1)
        }

        // #256: nor take a mode's Backspace.
        function test_backspace_reaches_the_mode() {
            var t = start("ouija")
            arrive(t, "ouija")
            var mode = page(t)
            mode.word = "AB"
            keyClick(Qt.Key_Backspace)
            tryCompare(mode, "word", "A")
        }

        function test_the_mode_last_open_shows_its_way_out_at_once() {
            var t = start("wetter")
            arrive(t, "wetter")
            compare(bar(t).shown, true)
        }

        function test_escape_twice_leads_to_the_player() {
            var t = start("garten")
            arrive(t, "garten")
            keyClick(Qt.Key_Escape)
            compare(findChild(page(t), "barPlayer").activeFocus, true)
            keyClick(Qt.Key_Escape)
            arrive(t, "jetzt")
        }

        function test_the_keys_work_in_a_mode() {
            var t = start("puls")
            arrive(t, "puls")
            keyClick(Qt.Key_Right, Qt.ControlModifier)
            compare(t.app.count("skip"), 1)
            keyClick(Qt.Key_Left, Qt.ControlModifier)
            compare(t.app.count("back"), 1)
            keyClick(Qt.Key_Up, Qt.ControlModifier)
            keyClick(Qt.Key_Down, Qt.ControlModifier)
            compare(t.app.count("setSetting"), 2)
            keyClick(Qt.Key_Comma, Qt.ControlModifier)
            tryVerify(function () { return page(t).objectName === "settings" })
        }
    }
}
