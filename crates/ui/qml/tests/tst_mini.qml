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

        // Over the card, not above it: the card keeps its size.
        function test_trouble_is_shown_over_the_card() {
            var t = open({ status: playing("a") })
            var height = t.mini.implicitHeight
            t.app.trouble = "no server"
            tryVerify(function () { return find(t.mini, "trouble").visible })
            wait(50)
            compare(t.mini.implicitHeight, height)
        }

        function test_the_height_stays_while_it_is_open() {
            var t = open({ status: playing("a") })
            var height = t.mini.implicitHeight
            function same(what) {
                wait(50)
                compare(t.mini.implicitHeight, height, what)
            }

            var long = song("b")
            long.title = "A title that is far too long for one line of the card and takes a second one"
            t.app.status = JSON.stringify({ song: long, position: 0, length: 100, paused: false })
            same("a long title")
            t.app.status = JSON.stringify({ song: song("c"), position: 0, length: 100, paused: false,
                                            sleep: { kind: "after", left: 750 } })
            same("the sleep timer")
            verify(find(t.mini, "sleepText").visible)
            verify(find(t.mini, "sleepText").text.indexOf("12:30") >= 0, find(t.mini, "sleepText").text)
            t.app.status = JSON.stringify({ song: song("c"), position: 0, length: 100, paused: false,
                                            sleep: { kind: "song", left: null } })
            same("until the song ends")
            // Between two songs there may be none for a moment.
            t.app.status = "{}"
            same("a moment without a song")
            verify(!find(t.mini, "nothing").visible)
            t.app.status = playing("d")
            same("the next song")
        }

        function test_nothing_on_for_good_takes_less_room() {
            var t = open({ status: playing("a") })
            var height = t.mini.implicitHeight
            t.app.status = "{}"
            tryVerify(function () { return find(t.mini, "nothing").visible }, 3000)
            tryVerify(function () { return t.mini.implicitHeight < height })
        }

        function made(values) {
            var fake = app(values)
            var mini = createTemporaryObject(windowMaker, root, { klang: fake })
            verify(mini, windowMaker.errorString())
            return { app: fake, window: mini }
        }

        function test_shown_only_once_the_status_is_there() {
            var t = made({})
            wait(150)
            verify(!t.window.visible, "shown before it knows anything")
            t.app.status = playing("a")
            tryCompare(t.window, "visible", true, 500)
        }

        function test_without_any_answer_it_shows_what_it_has() {
            var t = made({})
            wait(1000)
            verify(!t.window.visible)
            tryCompare(t.window, "visible", true, 1500)
        }

        function covered(id) {
            var heard = song(id)
            heard.cover = "c" + id
            return JSON.stringify({ song: heard, position: 0, length: 100, paused: false })
        }

        function test_the_cover_is_waited_for_only_so_long() {
            var t = made({ status: covered("a") })
            wait(100)
            verify(!t.window.visible, "shown without its cover")
            tryCompare(t.window, "visible", true, 600)
        }

        function test_the_cover_there_it_is_shown_at_once() {
            var t = made({ status: covered("a") })
            wait(20)
            verify(!t.window.visible)
            var picture = "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='4' height='4'/>"
            t.app.coverReady("ca", 600, picture)
            tryCompare(t.window, "visible", true, 150)
            compare(find(t.window.contentItem, "cover").arrived, 1)
            tryCompare(find(t.window.contentItem, "mini"), "opacity", 1)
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

        // The owner's three: the primary one is not the first.
        readonly property var screens: [{ virtualX: 0, virtualY: 960, width: 2560, height: 1440 },
                                        { virtualX: 2560, virtualY: 960, width: 2560, height: 1440 },
                                        { virtualX: 2987, virtualY: 0, width: 1536, height: 960 }]

        function corner(at) {
            var found = Mini.corner(Mini.point(at), screens)
            return found.screen + (found.top ? " top" : " bottom") + (found.left ? " left" : " right")
        }

        function test_the_corner_is_the_one_beside_the_click() {
            compare(corner("2500,2390"), "0 bottom right")
            compare(corner("40,2390"), "0 bottom left")
            compare(corner("2500,970"), "0 top right")
            compare(corner("10,970"), "0 top left")
            // Halves of the screen clicked, not of the desktop.
            compare(corner("2700,2000"), "1 bottom left")
            compare(corner("4500,20"), "2 top right")
        }

        // No screen is named then: Qt puts a window on the primary one.
        function test_a_click_on_no_screen_names_none() {
            compare(corner(""), "-1 bottom right")
            compare(corner("9000,9000"), "-1 bottom right")
            compare(corner("100,100"), "-1 bottom right")
        }

        function paced(tempo) {
            return JSON.stringify({ song: song("a"), next: null, position: 10, length: 100, paused: false, tempo: tempo })
        }

        function test_the_time_left_stays_readable_beside_the_mark_data() {
            var rows = []
            for (var tempo of [110, 200]) {
                rows.push({ tag: "minutes at " + tempo, tempo: tempo, sleep: { kind: "after", left: 750 } })
                rows.push({ tag: "song end at " + tempo, tempo: tempo, sleep: { kind: "song", left: null } })
            }
            return rows
        }
        function test_the_time_left_stays_readable_beside_the_mark(row) {
            var status = JSON.parse(paced(row.tempo))
            status.sleep = row.sleep
            var t = open({ status: JSON.stringify(status) })
            var left = find(t.mini, "sleepText")
            verify(find(t.mini, "tempo").visible)
            verify(left.visible)
            tryCompare(left, "truncated", false)
            // And the mark covers no other button.
            var mark = find(t.mini, "tempo")
            var box = mark.mapToItem(t.mini, 0, 0, mark.width, mark.height)
            for (var name of ["skip", "open", "sleep"]) {
                var other = find(t.mini, name)
                var its = other.mapToItem(t.mini, 0, 0, other.width, other.height)
                verify(box.x >= its.x + its.width || box.x + box.width <= its.x
                       || box.y >= its.y + its.height || box.y + box.height <= its.y, name)
            }
        }

        function test_the_mini_says_that_the_camera_is_on() {
            var status = JSON.parse(paced(200))
            status.sleep = { kind: "after", left: 750 }
            status.head = { state: "seen", yaw: 0 }
            var t = open({ status: JSON.stringify(status) })
            // On speakers the button shows nothing of the camera.
            t.app.settings = JSON.stringify({ dsp: { hearing: "headphones" } })
            var mark = find(t.mini, "headphones")
            verify(mark.visible)
            var sign = findChild(mark, "headSign")
            verify(sign.visible)
            verify(mark.Accessible.name !== "")
            verify(mark.Accessible.description !== "")
            var box = mark.mapToItem(t.mini, 0, 0, mark.width, mark.height)
            verify(box.x >= 0 && box.x + box.width <= t.mini.width && box.y + box.height <= t.mini.height)
            for (var name of ["skip", "volume", "open", "tempo"]) {
                var other = find(t.mini, name)
                var its = other.mapToItem(t.mini, 0, 0, other.width, other.height)
                verify(box.x >= its.x + its.width || box.x + box.width <= its.x
                       || box.y >= its.y + its.height || box.y + box.height <= its.y, name)
            }
            t.app.status = paced(100)
            verify(!sign.visible)
            verify(mark.visible)
        }

        function test_the_mini_marks_another_tempo_and_a_tap_resets_it() {
            var t = open({ status: paced(100) })
            var mark = find(t.mini, "tempo")
            verify(!mark.visible)
            t.app.status = paced(null)
            verify(!mark.visible)
            t.app.status = paced(110)
            verify(mark.visible)
            compare(mark.text, "110 %")
            waitForRendering(t.mini)
            mouseClick(mark)
            var call = t.app.calls[t.app.calls.length - 1]
            compare(call.kind + " " + call.args.join(","), "setTempo 100")
        }
    }
}
