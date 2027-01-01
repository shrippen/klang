import QtQuick
import QtTest

// Space in the real window: the control that Tab reached takes it; after a click, or with no
// control, it plays and pauses.
Item {
    id: root
    width: 100
    height: 100

    ShellCase {
        name: "SpaceKey"
        host: root

        readonly property var song: ({ id: "s", title: "T", artist: "A", duration: 90 })
        readonly property var stations: [
            { id: "one", ids: ["one"], kept: "one", name: "Hafenfunk", placeId: "n", place: "Nordhafen", country: "DE", gone: false },
            { id: "two", ids: ["two"], kept: "two", name: "Deichwelle", placeId: "n", place: "Nordhafen", country: "DE", gone: false }
        ]
        property Component otherWindow: Component { Window { width: 100; height: 100; visible: true } }

        function open() {
            var other = { id: "u", title: "U", artist: "B", duration: 90 }
            var t = start("jetzt", { width: 1200, height: 800 }, {
                status: JSON.stringify({ song: song, position: 1, paused: false }),
                queue: JSON.stringify({ playing: 1, waits: null, entries: [{ key: 1, song: song }, { key: 2, song: other }] })
            })
            arrive(t, "jetzt")
            return t
        }
        function find(t, name) {
            var item = null
            tryVerify(function () { item = findChild(page(t), name); return item !== null && item.visible }, 5000, name)
            return item
        }
        // With Tab, as a person does, from the window's start.
        function tabTo(t, item) {
            for (var i = 0; i < 80 && t.window.activeFocusItem !== item; i++) {
                keyClick(Qt.Key_Tab)
                wait(10)
            }
            compare(t.window.activeFocusItem, item)
        }
        function space(t) {
            keyClick(Qt.Key_Space)
            wait(20)
            return t.app.count("pause")
        }
        // Another program takes the window's place, and gives it back.
        function away(t) {
            var other = createTemporaryObject(otherWindow, null)
            other.requestActivate()
            tryCompare(t.window, "active", false)
            other.close()
            t.window.requestActivate()
            tryCompare(t.window, "active", true)
            wait(50)
        }
        function click(item) {
            mouseClick(item, 20, item.height / 2)
            wait(50)
        }
        function clickedSong(t) {
            var row = find(t, "song")
            click(row)
            compare(t.window.activeFocusItem, row)
            return row
        }
        function clickedStation(t) {
            t.app.settings = '{"radio-browser":true}'
            keyClick(Qt.Key_4, Qt.ControlModifier)
            tryVerify(function () { return findChild(page(t), "keptList") !== null })
            t.app.kept = JSON.stringify(stations)
            var row = find(t, "kept0")
            wait(50)
            click(row)
            compare(t.window.activeFocusItem, row)
            compare(t.app.count("tuneStation"), 1)
            return row
        }
        function mix(t) {
            mouseClick(find(t, "mixRow"))
            var chip = find(t, "length 20")
            var view = chip
            while (view.length === undefined) {
                view = view.parent
            }
            return { chip: chip, view: view }
        }

        function test_a_chip_reached_by_tab_is_chosen() {
            var t = open()
            keyClick(Qt.Key_2, Qt.ControlModifier)
            var m = mix(t)
            tabTo(t, m.chip)
            compare(space(t), 0)
            compare(m.view.length, 20)
        }

        function test_a_chip_clicked_leaves_space_to_the_player() {
            var t = open()
            keyClick(Qt.Key_2, Qt.ControlModifier)
            var m = mix(t)
            tabTo(t, m.chip)
            mouseClick(m.chip)
            wait(20)
            compare(space(t), 1)
        }

        function test_the_tab_bar_reached_by_tab_takes_space() {
            var t = open()
            var bar = find(t, "sideBar")
            var taken = 0
            bar.activated.connect(function () { taken++ })
            tabTo(t, bar)
            compare(space(t), 0)
            compare(taken, 1)
        }

        function test_a_row_reached_by_tab_takes_space() {
            var t = open()
            var row = find(t, "mixRow")
            var taken = 0
            row.clicked.connect(function () { taken++ })
            tabTo(t, row)
            compare(space(t), 0)
            compare(taken, 1)
        }

        // The row takes the focus by a click, and Space stays the player's.
        function test_a_row_clicked_leaves_space_to_the_player() {
            var t = open()
            var row = find(t, "song")
            mouseClick(row, 60, row.height / 2)
            wait(50)
            compare(t.window.activeFocusItem, row)
            var jumps = t.app.count("jump")
            compare(space(t), 1)
            compare(t.app.count("jump"), jumps)
        }

        // Moved on with the keys, the next row takes it again.
        function test_a_row_reached_by_tab_after_a_click_takes_space() {
            var t = open()
            var row = find(t, "song")
            mouseClick(row, 60, row.height / 2)
            wait(50)
            var mixRow = find(t, "mixRow")
            var taken = 0
            mixRow.clicked.connect(function () { taken++ })
            tabTo(t, mixRow)
            compare(space(t), 0)
            compare(taken, 1)
        }

        function test_a_row_clicked_leaves_space_after_another_window() {
            var t = open()
            var row = clickedSong(t)
            var jumps = t.app.count("jump")
            away(t)
            compare(t.window.activeFocusItem, row)
            compare(space(t), 1)
            compare(t.app.count("jump"), jumps)
        }

        function test_a_row_clicked_leaves_space_after_the_settings() {
            var t = open()
            var row = clickedSong(t)
            var jumps = t.app.count("jump")
            var player = page(t)
            mouseClick(find(t, "sideGear"))
            settings(t)
            var back = findChild(t.window, "goBack")
            mouseClick(back)
            tryVerify(function () { return page(t) === player && player.isCurrentPage })
            wait(100)
            compare(t.window.activeFocusItem, row)
            compare(space(t), 1)
            compare(t.app.count("jump"), jumps)
        }

        function test_a_station_clicked_leaves_space_after_another_tab() {
            var t = open()
            var row = clickedStation(t)
            var bar = find(t, "sideBar")
            mouseClick(bar, bar.tabAt(1).x + 5, bar.height / 2)
            tryVerify(function () { return t.window.activeFocusItem !== row })
            wait(50)
            mouseClick(bar, bar.tabAt(2).x + 5, bar.height / 2)
            tryVerify(function () { return t.window.activeFocusItem === row })
            compare(space(t), 1)
            compare(t.app.count("tuneStation"), 1)
        }

        function test_a_station_dropped_by_its_star_leaves_space_to_the_player() {
            var t = open()
            var row = clickedStation(t)
            mouseClick(findChild(row, "keep"))
            compare(t.app.count("dropStation"), 1)
            t.app.kept = JSON.stringify([stations[1]])
            tryVerify(function () { var next = findChild(page(t), "kept0"); return next !== null && next.activeFocus })
            wait(50)
            compare(space(t), 1)
            compare(t.app.count("tuneStation"), 1)
        }

        function test_a_row_reached_by_tab_takes_space_after_another_window() {
            var t = open()
            var row = find(t, "mixRow")
            var taken = 0
            row.clicked.connect(function () { taken++ })
            tabTo(t, row)
            away(t)
            compare(t.window.activeFocusItem, row)
            compare(space(t), 0)
            compare(taken, 1)
        }

        // A text field keeps keys to itself: Tab from it counts all the same.
        function test_tab_from_a_text_field_counts() {
            var t = open()
            var field = find(t, "words")
            mouseClick(field)
            wait(20)
            keyClick(Qt.Key_Tab)
            var at = t.window.activeFocusItem
            verify(at !== field)
            var row = find(t, "mixRow")
            var taken = 0
            row.clicked.connect(function () { taken++ })
            tabTo(t, row)
            compare(space(t), 0)
            compare(taken, 1)
        }

        // A popup lies over the window: a click in it counts too.
        function test_a_click_in_a_popup_leaves_space_to_the_player() {
            var t = open()
            var row = find(t, "mixRow")
            tabTo(t, row)
            var palette = findChild(page(t), "palette")
            keyClick(Qt.Key_K, Qt.ControlModifier)
            tryCompare(palette, "opened", true)
            mouseClick(palette.contentItem, 5, 5)
            wait(20)
            keyClick(Qt.Key_Escape)
            tryCompare(palette, "visible", false)
            tryVerify(function () { return t.window.activeFocusItem === row })
            compare(space(t), 1)
        }

        // A way's song says what is on it and does nothing: the player keeps the key.
        function test_a_row_without_action_leaves_space_to_the_player() {
            var t = open()
            keyClick(Qt.Key_2, Qt.ControlModifier)
            var view = mix(t).view
            view.wanted = 10
            view.show({ songs: [song], same: false })
            var row = null
            tryVerify(function () { row = findChild(view, "waySong"); return row !== null })
            wait(50)
            tabTo(t, row)
            compare(space(t), 1)
        }

        // Nothing to press on a slider: the player keeps the key.
        function test_a_slider_leaves_space_to_the_player() {
            var t = open()
            tabTo(t, find(t, "seek"))
            compare(space(t), 1)
        }

        function test_a_button_reached_by_tab_is_pressed() {
            var t = open()
            tabTo(t, find(t, "skip"))
            compare(space(t), 0)
            compare(t.app.count("skip"), 1)
        }

        function test_a_filter_value_reached_by_arrow_is_picked() {
            var t = open()
            keyClick(Qt.Key_3, Qt.ControlModifier)
            mouseClick(find(t, "addFilter"))
            var popup = findChild(page(t), "filterPopup")
            tryCompare(popup, "opened", true)
            t.app.albums = JSON.stringify([{ id: "a", name: "A", artist: "Ada", artistId: "ar", year: null,
                                             cover: null, genre: "Jazz", songs: [] }])
            t.app.end("albums", "ok")
            var values = findChild(popup.contentItem, "filterValues")
            tryVerify(function () { return values.visible && values.count > 0 })
            var picked = 0
            popup.toggled.connect(function () { picked++ })
            var search = findChild(popup.contentItem, "filterSearch")
            tryVerify(function () { return search.activeFocus })
            keyClick(Qt.Key_Down)
            // The list hands them to its current row.
            tryVerify(function () { return values.activeFocus })
            compare(space(t), 0)
            compare(picked, 1)
        }
    }
}
