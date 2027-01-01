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
