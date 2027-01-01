import QtQuick
import QtQuick.Controls as QQC2
import QtTest

// `PlayKey` watches every press from above the popups. It takes none: popups close and hold
// as before, and wheel, drag, hover, double click and touch reach what lies under it.
Item {
    id: root
    width: 100
    height: 100

    ShellCase {
        name: "SpaceKeyPopups"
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

        function sleepMenu(t) {
            mouseClick(find(t, "sleep"))
            return findChild(page(t), "sleepMenu")
        }
        function commands(t) {
            keyClick(Qt.Key_K, Qt.ControlModifier)
            return findChild(page(t), "palette")
        }
        function filters(t) {
            keyClick(Qt.Key_3, Qt.ControlModifier)
            mouseClick(find(t, "addFilter"))
            var popup = findChild(page(t), "filterPopup")
            tryCompare(popup, "opened", true)
            t.app.albums = JSON.stringify([{ id: "a", name: "A", artist: "Ada", artistId: "ar", year: 1990,
                                             cover: null, genre: "Jazz", songs: [] }])
            t.app.end("albums", "ok")
            return popup
        }

        function test_a_press_beside_closes_data() {
            return [{ tag: "menu", how: sleepMenu }, { tag: "palette", how: commands },
                    { tag: "filters", how: filters }]
        }
        function test_a_press_beside_closes(data) {
            var t = open()
            var popup = data.how(t)
            tryCompare(popup, "opened", true)
            mouseClick(t.window.contentItem, t.window.width - 5, t.window.height - 5)
            tryCompare(popup, "visible", false)
        }

        function test_a_click_in_a_menu_works() {
            var t = open()
            var menu = sleepMenu(t)
            tryCompare(menu, "opened", true)
            mouseClick(findChild(menu.contentItem, "sleep15"))
            compare(t.app.count("sleep"), 1)
            tryCompare(menu, "visible", false)
        }

        function test_a_click_in_the_palette_works() {
            var t = open()
            var palette = commands(t)
            tryCompare(palette, "opened", true)
            var ran = 0
            palette.triggered.connect(function () { ran++ })
            wait(50)
            // The first command, under the search field.
            mouseClick(palette.contentItem, palette.contentItem.width / 2, 70)
            compare(ran, 1)
        }

        function test_a_click_in_the_filters_works() {
            var t = open()
            var popup = filters(t)
            var decade = null
            tryVerify(function () { decade = findChild(popup.contentItem, "section:decade"); return decade !== null })
            wait(50)
            mouseClick(decade)
            compare(popup.section, "decade")
            verify(popup.opened)
        }

        // A modal popup keeps the page behind it.
        function test_a_modal_popup_keeps_the_page() {
            var t = open()
            var skip = find(t, "skip")
            var palette = commands(t)
            tryCompare(palette, "opened", true)
            verify(palette.modal)
            mouseClick(skip)
            compare(t.app.count("skip"), 0)
            tryCompare(palette, "visible", false)
            mouseClick(skip)
            compare(t.app.count("skip"), 1)
        }

        function test_the_wheel_and_a_drag_reach_the_volume() {
            var t = open()
            var volume = find(t, "volume")
            // While the list still rolls into place the wheel is the list's (`NotchWheel`).
            wait(500)
            mouseWheel(volume, volume.width / 2, volume.height / 2, 0, -120)
            tryVerify(function () { return t.app.count("setSetting") > 0 })
            var turned = t.app.count("setSetting")
            mouseDrag(volume, volume.width / 4, volume.height / 2, volume.width / 2, 0)
            tryVerify(function () { return t.app.count("setSetting") > turned })
        }

        function test_hover_reaches_a_button() {
            var t = open()
            var sleep = find(t, "sleep")
            // Moved a little again and again, as a hand does: a page still laying itself out may
            // slide the button away from under a pointer that rests.
            var x = 0
            tryVerify(function () {
                x = (x + 1) % 4
                mouseMove(sleep, sleep.width / 2 + x, sleep.height / 2)
                return sleep.hovered && sleep.QQC2.ToolTip.visible
            })
        }

        function test_a_double_click_reaches_a_row() {
            var t = open()
            var row = find(t, "song")
            mouseDoubleClickSequence(row, 60, row.height / 2)
            tryVerify(function () { return t.app.count("jump") > 0 })
        }

        function tap(item, x, y) {
            var touch = touchEvent(item)
            touch.press(0, item, x, y).commit()
            touch.release(0, item, x, y).commit()
            wait(50)
        }

        function test_touch_works_and_gives_space_back() {
            var t = open()
            var row = find(t, "mixRow")
            for (var i = 0; i < 80 && t.window.activeFocusItem !== row; i++) {
                keyClick(Qt.Key_Tab)
                wait(10)
            }
            compare(t.window.activeFocusItem, row)
            var skip = find(t, "skip")
            tap(skip, skip.width / 2, skip.height / 2)
            compare(t.app.count("skip"), 1)
            row.forceActiveFocus()
            keyClick(Qt.Key_Space)
            compare(t.app.count("pause"), 1)
        }

        function test_a_touch_beside_closes_a_menu() {
            var t = open()
            var menu = sleepMenu(t)
            tryCompare(menu, "opened", true)
            tap(t.window.contentItem, t.window.width - 5, t.window.height - 5)
            tryCompare(menu, "visible", false)
        }
    }
}
