import QtQuick
import QtTest

// Where the keys are after the player shows something else, narrow (one card) and wide (a
// second one beside "Jetzt"): they move only off what is no longer seen.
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

        // From a control of one tab, by the keys, to the next: it is hidden, the keys follow.
        function test_the_keys_follow_the_tab() {
            var t = open(narrow)
            findChild(holder(t, 1), "skip").forceActiveFocus(Qt.TabFocusReason)
            var round = [3, 4, 5, 1, 3, 1, 5, 2]
            round.forEach(function (digit) {
                go(t, digit)
                tryVerify(function () { return keysIn(t, digit) }, 1000, "tab " + digit + ": " + t.window.activeFocusItem)
            })
        }

        // Beside the player: from section to section.
        function test_the_keys_follow_the_section() {
            var t = open(wide)
            go(t, 5)
            row(holder(t, 5), "haiku").forceActiveFocus(Qt.TabFocusReason)
            var round = [3, 4, 5, 2]
            round.forEach(function (digit) {
                go(t, digit)
                tryVerify(function () { return keysIn(t, digit) }, 1000, "tab " + digit + ": " + t.window.activeFocusItem)
            })
        }

        // What is still seen keeps the keys.
        function test_a_control_still_seen_keeps_the_keys_data() {
            return ["skip", "booklet"].map(function (name) { return { tag: name, name: name } })
        }
        function test_a_control_still_seen_keeps_the_keys(data) {
            var t = open(wide)
            var item = findChild(page(t), data.name)
            tryVerify(function () { return item.visible })
            item.forceActiveFocus(Qt.TabFocusReason)
            go(t, 3)
            go(t, 5)
            compare(t.window.activeFocusItem, item)
            page(t).openBooklet({ id: "s", title: "T", artist: "A" })
            wait(100)
            compare(t.window.activeFocusItem, item)
        }

        // Keys on no control stay there, and Space stays the player's.
        function test_keys_on_no_control_stay_data() {
            return [{ tag: "narrow", width: narrow }, { tag: "wide", width: wide }]
        }
        function test_keys_on_no_control_stay(data) {
            var t = open(data.width)
            go(t, 5)
            go(t, 4)
            keyClick(Qt.Key_Space)
            compare(t.app.count("pause"), 1)
        }

        // Words are typed into the field from every tab, a space among them too.
        function test_words_are_typed_beside_the_player_data() {
            var rows = []
            var tabs = [1, 3, 4, 5]
            tabs.forEach(function (digit) {
                rows.push({ tag: "abc from " + digit, digit: digit, words: "abc" })
                rows.push({ tag: "a b from " + digit, digit: digit, words: "a b" })
            })
            return rows
        }
        function type(words) {
            for (var i = 0; i < words.length; i++) {
                keyClick(words[i] === " " ? Qt.Key_Space : words[i])
                wait(30)
            }
        }
        function test_words_are_typed_beside_the_player(data) {
            var t = open(wide)
            if (data.digit !== 1) {
                go(t, data.digit)
            }
            var field = findChild(page(t), "words")
            mouseClick(field)
            type(data.words)
            compare(field.text, data.words)
            verify(field.activeFocus, "" + t.window.activeFocusItem)
            compare(t.app.count("pause"), 0)
        }

        function test_find_takes_the_words_data() {
            return [{ tag: "narrow", width: narrow }, { tag: "wide", width: wide }]
        }
        function test_find_takes_the_words(data) {
            var t = open(data.width)
            go(t, 3)
            keyClick(Qt.Key_F, Qt.ControlModifier)
            wait(100)
            type("abc")
            compare(findChild(page(t), "words").text, "abc")
        }

        function test_the_palette_s_search_keeps_the_field_data() {
            return [{ tag: "narrow", width: narrow }, { tag: "wide", width: wide }]
        }
        function test_the_palette_s_search_keeps_the_field(data) {
            var t = open(data.width)
            go(t, 3)
            var palette = findChild(page(t), "palette")
            keyClick(Qt.Key_K, Qt.ControlModifier)
            tryCompare(palette, "opened", true)
            type("zzz")
            keyClick(Qt.Key_Return)
            tryCompare(palette, "visible", false)
            wait(100)
            var field = findChild(page(t), "words")
            compare(field.text, "zzz")
            verify(field.activeFocus, "" + t.window.activeFocusItem)
        }

        // A narrower window hides a card: no key acts on what was on it.
        function test_a_narrower_window_takes_the_keys_off_the_hidden_card() {
            var t = open(wide)
            go(t, 3)
            var skip = findChild(page(t), "skip")
            skip.forceActiveFocus(Qt.TabFocusReason)
            t.window.width = narrow
            tryVerify(function () { return !page(t).wide })
            tryVerify(function () { return keysIn(t, 3) }, 1000, "" + t.window.activeFocusItem)
            keyClick(Qt.Key_Return)
            compare(t.app.count("skip"), 0)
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

        // The bar takes no keys by a tap: they leave the hidden row all the same.
        function test_another_tab_by_tap_takes_the_keys_off_the_hidden_row() {
            var t = open(narrow)
            go(t, 5)
            row(holder(t, 5), "haiku").forceActiveFocus(Qt.TabFocusReason)
            page(t).tab = 3 // the stations
            tryVerify(function () { return keysIn(t, 4) }, 1000, "" + t.window.activeFocusItem)
            keyClick(Qt.Key_Return)
            compare(t.window.mode, "jetzt")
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
