import QtQuick
import QtQuick.Window
import QtTest
import ".."
import "../mini.js" as Mini

// The miniplayer and its window against the fake app.
Item {
    id: root
    width: 460
    height: 640

    TestCase {
        name: "Mini"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../MiniPlayer.qml"))
        property Component windowMaker: Qt.createComponent(Qt.resolvedUrl("../MiniWindow.qml"))
        property Component spy: Component { SignalSpy {} }
        property Component elsewhere: Component { Window { width: 40; height: 40; visible: true } }

        function song(id) {
            return { id: id, title: "Title " + id, artist: "Artist", album: "Album", duration: 100, cover: null }
        }

        function playing(id) {
            return JSON.stringify({ song: song(id), next: null, position: 10, length: 100, paused: false })
        }

        function app(values) {
            var fake = createTemporaryObject(fakeMaker, root, values)
            verify(fake, fakeMaker.errorString())
            return fake
        }

        function open(values) {
            var fake = app(values)
            var mini = createTemporaryObject(maker, root, { app: fake })
            verify(mini, maker.errorString())
            waitForRendering(mini)
            return { app: fake, mini: mini }
        }

        function find(item, name) {
            var found = findChild(item, name)
            verify(found, name)
            return found
        }

        function test_a_song_shows_its_controls() {
            var t = open({ status: playing("a") })
            var names = ["cover", "open", "seek", "back", "play", "skip", "volume", "heart", "sleep"]
            names.forEach(function (name) { verify(find(t.mini, name).visible, name) })
            verify(!find(t.mini, "shuffle").visible)
            verify(!find(t.mini, "repeat").visible)
            verify(!find(t.mini, "nothing").visible)
            // The plain slider: no waveform is asked for.
            compare(t.app.count("wave"), 0)
        }

        // The buttons' tips name these keys.
        function test_the_player_keys_work() {
            var fake = app({ status: playing("a"), settings: JSON.stringify({ output: { volume: 0.5 } }) })
            var window = createTemporaryObject(windowMaker, root, { klang: fake })
            tryCompare(window, "active", true)
            keyClick(Qt.Key_Space)
            keyClick(Qt.Key_Right, Qt.ControlModifier)
            keyClick(Qt.Key_Left, Qt.ControlModifier)
            keyClick(Qt.Key_Up, Qt.ControlModifier)
            compare(fake.calls.map(function (c) { return c.kind }).filter(function (k) { return k !== "cover" }).join(" "),
                    "pause skip back setSetting")
        }

        // Without layer shell: the panel lies on the edge the click came from.
        function test_the_plain_window_keeps_off_the_panel() {
            var fake = app({ status: playing("a") })
            var window = createTemporaryObject(windowMaker, root, { klang: fake, corner: { screen: 0, top: true, left: true }, panelHeight: 44, panelWidth: 0 })
            compare(window.y, window.Screen.virtualY + 44 + window.gap)
            compare(window.x, window.Screen.virtualX + window.gap)
        }

        function test_the_buttons_ask_the_app() {
            var t = open({ status: playing("a") })
            mouseClick(find(t.mini, "play"))
            mouseClick(find(t.mini, "skip"))
            mouseClick(find(t.mini, "back"))
            compare(t.app.calls.map(function (c) { return c.kind }).filter(function (k) { return k !== "cover" }).join(" "),
                    "pause skip back")
        }

        function test_nothing_on_leaves_only_the_way_to_the_window() {
            var t = open({})
            verify(find(t.mini, "nothing").visible)
            verify(!find(t.mini, "seek").visible)
            verify(!find(t.mini, "play").visible)
            var spied = createTemporaryObject(spy, root, { target: t.mini, signalName: "openAsked" })
            mouseClick(find(t.mini, "open"))
            compare(spied.count, 1)
        }

        function test_trouble_is_shown_above_the_rest() {
            var t = open({ status: playing("a") })
            var height = t.mini.implicitHeight
            t.app.trouble = "no server"
            tryVerify(function () { return find(t.mini, "trouble").visible })
            tryVerify(function () { return t.mini.implicitHeight > height })
        }

        function window() {
            var mini = createTemporaryObject(windowMaker, root, { klang: app({ status: playing("a") }) })
            verify(mini, windowMaker.errorString())
            tryCompare(mini, "active", true)
            return mini
        }

        // The window is small: the menu is moved to fit, not cut off.
        function test_the_sleep_menu_fits_the_window() {
            var mini = window()
            var card = find(mini.contentItem, "mini")
            mouseClick(find(card, "sleep"))
            var menu = find(card, "sleepMenu")
            tryCompare(menu, "opened", true)
            var top = menu.contentItem.mapToItem(card, 0, 0).y
            verify(top >= 0 && top + menu.contentItem.height <= mini.height, top + " + " + menu.contentItem.height + " in " + mini.height)
            mouseClick(find(card, "sleep15"))
            compare(mini.klang.calls[mini.klang.calls.length - 1].kind, "sleep")
        }

        function test_escape_closes_the_sleep_menu_first() {
            var mini = window()
            var spied = createTemporaryObject(spy, root, { target: mini, signalName: "closeAsked" })
            var card = find(mini.contentItem, "mini")
            mouseClick(find(card, "sleep"))
            var menu = find(card, "sleepMenu")
            tryCompare(menu, "opened", true)
            keyClick(Qt.Key_Escape)
            tryCompare(menu, "visible", false)
            compare(spied.count, 0)
        }

        function test_escape_asks_to_close() {
            var mini = window()
            var spied = createTemporaryObject(spy, root, { target: mini, signalName: "closeAsked" })
            keyClick(Qt.Key_Escape)
            tryCompare(spied, "count", 1)
        }

        function test_losing_the_focus_hides_it() {
            var mini = window()
            var spied = createTemporaryObject(spy, root, { target: mini, signalName: "abandoned" })
            // Not a transient child of the mini's: that one would still count as in front.
            var other = createTemporaryObject(elsewhere, null)
            other.requestActivate()
            tryCompare(spied, "count", 1)
            verify(!mini.visible)
        }

        function test_where_the_click_was() {
            compare(Mini.point(""), null)
            compare(Mini.point("0,0"), null)
            compare(Mini.point("x,1"), null)
            compare(Mini.point("-5,30").x, -5)
            compare(Mini.point("-5,30").y, 30)
        }

        function corner(at) {
            var screens = [{ virtualX: 0, virtualY: 0, width: 1920, height: 1080 },
                           { virtualX: 1920, virtualY: 0, width: 1280, height: 720 }]
            var found = Mini.corner(Mini.point(at), screens)
            return found.screen + (found.top ? " top" : " bottom") + (found.left ? " left" : " right")
        }

        function test_the_corner_is_the_one_beside_the_click() {
            compare(corner(""), "0 bottom right")
            compare(corner("1800,1060"), "0 bottom right")
            compare(corner("40,1060"), "0 bottom left")
            compare(corner("1800,10"), "0 top right")
            compare(corner("10,10"), "0 top left")
            // Halves of the screen clicked, not of the desktop.
            compare(corner("2000,700"), "1 bottom left")
            compare(corner("3100,20"), "1 top right")
            compare(corner("9000,9000"), "0 bottom right")
        }
    }
}
