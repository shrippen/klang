import QtQuick
import QtTest
import org.kde.kirigami as Kirigami
import ".."

// The menu of the window.
Item {
    width: 460
    height: 900

    Component {
        id: windowComponent
        Kirigami.ApplicationWindow {
            id: window
            width: 460
            height: 900
            visible: true
            property string pickedId
            property int quits: 0
            globalDrawer: ModeDrawer {
                modes: {
                    var list = []
                    for (var i = 0; i < 40; i++) {
                        list.push({ id: "m" + i, de: "Modus " + i, en: "Mode " + i })
                    }
                    return list
                }
                current: "m0"
                onPicked: function (id) { window.pickedId = id }
                onQuitPicked: window.quits++
            }
        }
    }

    TestCase {
        name: "ModeDrawer"
        when: windowShown

        function flickable(item) {
            if (!item) {
                return null
            }
            if (item.contentY !== undefined && item.contentHeight > item.height) {
                return item
            }
            for (var i = 0; i < (item.children || []).length; i++) {
                var found = flickable(item.children[i])
                if (found) {
                    return found
                }
            }
            return null
        }

        // Kirigami scrolls a row on when an entry is marked before the menu has a height, and
        // the first one is out of sight.
        function test_the_first_entry_is_in_view_data() {
            return [{ tag: "marked at once", wait: -1 }, { tag: "marked after the window", wait: 0 },
                    { tag: "marked later", wait: 100 }]
        }
        function test_the_first_entry_is_in_view(data) {
            var window = createTemporaryObject(windowComponent, parent)
            var drawer = window.globalDrawer
            if (data.wait >= 0) {
                drawer.current = ""
                wait(data.wait)
                drawer.current = "m0"
            }
            drawer.open()
            tryCompare(drawer, "opened", true)
            var view = flickable(drawer.contentItem)
            verify(view, "no list in the menu")
            compare(view.contentY, 0)
            tryVerify(function () { return drawer.actions[0].checked })
        }

        function test_an_entry_opens_its_mode() {
            var window = createTemporaryObject(windowComponent, parent)
            window.globalDrawer.actions[3].trigger()
            compare(window.pickedId, "m3")
        }

        function test_the_last_entry_quits() {
            var window = createTemporaryObject(windowComponent, parent)
            var entries = window.globalDrawer.actions
            entries[entries.length - 1].trigger()
            compare(window.quits, 1)
        }
    }
}
