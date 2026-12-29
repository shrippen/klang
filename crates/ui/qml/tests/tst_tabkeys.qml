import QtQuick
import QtTest

// Where the keys are after another tab of the player came up, narrow (one card) and wide (a
// second one beside "Jetzt").
Item {
    id: root
    width: 100
    height: 100

    ShellCase {
        name: "TabKeys"
        host: root

        readonly property int narrow: 460
        readonly property int wide: 1280
        readonly property var song: JSON.stringify({ song: { id: "s", title: "T", artist: "A", duration: 90 }, position: 1, paused: false })

        function albums(n) {
            var out = []
            for (var i = 0; i < n; i++) {
                out.push({ id: "al" + i, name: "Album " + i, artist: "Ada", artistId: "ar", year: null, cover: null, songs: [] })
            }
            return out
        }

        function open(width) {
            // The dial takes the keys only with cuts on it.
            var cuts = JSON.stringify([{ id: "decade:1980", kind: "decade", songs: 20 },
                                       { id: "decade:1990", kind: "decade", songs: 20 }])
            var t = start("jetzt", { width: width, height: 700 }, { status: song, stations: cuts })
            arrive(t, "jetzt")
            return t
        }
        // By its key, with the albums there.
        function go(t, digit) {
            keyClick(Qt.Key_0 + digit, Qt.ControlModifier)
            if (digit === 3) {
                var grid = null
                tryVerify(function () { grid = findChild(page(t), "albums"); return grid !== null && grid.width > 0 })
                if (grid.count === 0) {
                    t.app.albums = JSON.stringify(albums(9))
                    t.app.end("albums", "ok")
                    tryCompare(grid, "count", 9)
                }
            }
            wait(100)
        }
        // What holds the tab `digit`.
        function holder(t, digit) {
            var names = [null, "now", "words", "albums", "dial", "modes"]
            var item = findChild(page(t), names[digit])
            // The albums' list lies below the tab's choosers: all of the tab counts.
            while (digit === 3 && item && item.first === undefined) {
                item = item.parent
            }
            while (digit === 4 && item && item.tune === undefined) {
                item = item.parent
            }
            return item
        }
        function within(item, outer) {
            for (var i = item; i; i = i.parent) {
                if (i === outer) {
                    return true
                }
            }
            return false
        }
        function keysIn(t, digit) {
            var at = t.window.activeFocusItem
            return at !== null && at.visible && within(at, holder(t, digit))
        }

        function test_the_keys_follow_the_tab_data() {
            return [{ tag: "narrow", width: narrow, round: [2, 3, 4, 5, 1, 3, 1, 5, 2] },
                    { tag: "wide", width: wide, round: [3, 4, 5, 2, 5, 3] }]
        }
        function test_the_keys_follow_the_tab(data) {
            var t = open(data.width)
            data.round.forEach(function (digit) {
                go(t, digit)
                tryVerify(function () { return keysIn(t, digit) }, 1000, "tab " + digit + ": " + t.window.activeFocusItem)
            })
        }

        // #224's neighbour: a mode's row kept the keys under another tab, and Enter opened it.
        function test_enter_opens_no_mode_that_is_not_seen_data() {
            return [{ tag: "460", width: 460 }, { tag: "900", width: 900 }, { tag: "1280", width: 1280 }]
        }
        function test_enter_opens_no_mode_that_is_not_seen(data) {
            var t = open(data.width)
            go(t, 5)
            var tab = holder(t, 5)
            row(tab, "haiku").forceActiveFocus(Qt.TabFocusReason)
            go(t, 4)
            keyClick(Qt.Key_Return)
            wait(100)
            compare(t.window.mode, "jetzt")
        }

        // As a tap on the bar does it: nothing unseen acts, and Space stays the player's.
        function test_another_tab_by_tap_leaves_enter_and_space_harmless() {
            var t = open(narrow)
            go(t, 5)
            row(holder(t, 5), "haiku").forceActiveFocus(Qt.TabFocusReason)
            page(t).tab = 3
            wait(100)
            keyClick(Qt.Key_Return)
            compare(t.window.mode, "jetzt")
            keyClick(Qt.Key_Space)
            compare(t.app.count("pause"), 1)
        }

        function test_the_keys_come_back_where_they_were_data() {
            return [{ tag: "narrow", width: narrow }, { tag: "wide", width: wide }]
        }
        function test_the_keys_come_back_where_they_were(data) {
            var t = open(data.width)
            go(t, 5)
            var mode = row(holder(t, 5), "haiku")
            mode.forceActiveFocus(Qt.TabFocusReason)
            go(t, 3)
            var grid = findChild(page(t), "albums")
            var tile = grid.itemAtIndex(1).children[0]
            tile.forceActiveFocus(Qt.TabFocusReason)
            go(t, 4)
            go(t, 3)
            tryVerify(function () { return t.window.activeFocusItem === tile }, 1000, "albums: " + t.window.activeFocusItem)
            go(t, 5)
            tryVerify(function () { return t.window.activeFocusItem === row(holder(t, 5), "haiku") }, 1000, "modes: " + t.window.activeFocusItem)
        }

        function test_the_keys_come_back_to_now() {
            var t = open(narrow)
            var skip = findChild(holder(t, 1), "skip")
            skip.forceActiveFocus(Qt.TabFocusReason)
            go(t, 5)
            go(t, 1)
            tryVerify(function () { return t.window.activeFocusItem === skip })
        }

        // Whoever walks the bar or stands on the gear keeps the keys.
        function test_the_bar_and_the_gear_keep_the_keys_data() {
            return [{ tag: "narrow bar", width: narrow, name: "tabBar" }, { tag: "narrow gear", width: narrow, name: "gear" },
                    { tag: "wide bar", width: wide, name: "sideBar" }, { tag: "wide gear", width: wide, name: "sideGear" }]
        }
        function test_the_bar_and_the_gear_keep_the_keys(data) {
            var t = open(data.width)
            var item = findChild(page(t), data.name)
            item.forceActiveFocus(Qt.TabFocusReason)
            go(t, 4)
            go(t, 5)
            compare(t.window.activeFocusItem, item)
        }

        function test_a_command_of_the_palette_takes_the_keys_along_data() {
            return [{ tag: "narrow", width: narrow }, { tag: "wide", width: wide }]
        }
        function test_a_command_of_the_palette_takes_the_keys_along(data) {
            var t = open(data.width)
            go(t, 3)
            findChild(page(t), "albums").itemAtIndex(0).children[0].forceActiveFocus(Qt.TabFocusReason)
            var palette = findChild(page(t), "palette")
            keyClick(Qt.Key_K, Qt.ControlModifier)
            tryCompare(palette, "opened", true)
            palette.triggered("tab:modes")
            palette.close()
            tryCompare(palette, "visible", false)
            tryVerify(function () { return keysIn(t, 5) }, 1000, "" + t.window.activeFocusItem)
        }
    }
}
