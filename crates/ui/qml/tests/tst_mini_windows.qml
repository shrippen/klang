import QtQuick
import QtQuick.Window
import QtTest
import ".."

// Which window is open: the big one, the miniplayer, or both.
Item {
    id: root
    width: 200
    height: 200

    TestCase {
        name: "Windows"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../Windows.qml"))
        property Component spy: Component { SignalSpy {} }
        property Component bigForm: Component {
            Window {
                property var klang
                title: "big"
                width: 100
                height: 100
                visible: true
            }
        }

        property Component stateMaker: Qt.createComponent(Qt.resolvedUrl("../MilkdropState.qml"))
        property Component fullForm: Component {
            Window {
                property var klang
                property var milk
                signal closeAsked()
                title: "full"
                width: 100
                height: 100
            }
        }

        function withMilk() {
            var milk = createTemporaryObject(stateMaker, root)
            var t = start({ milk: milk, fullForm: fullForm })
            t.windows.openBig()
            t.milk = milk
            return t
        }

        function test_full_screen_opens_on_the_big_windows_screen_and_closes() {
            var t = withMilk()
            t.milk.askFull()
            var full = t.windows.full
            verify(full)
            tryCompare(full, "visibility", Window.FullScreen)
            compare(full.screen.name, t.windows.big.screen.name)
            verify(full.milk === t.milk)
            t.milk.askFull()
            compare(t.windows.full, null)
            verify(t.windows.big.visible)
            compare(t.done.count, 0)

            t.milk.askFull()
            t.windows.full.closeAsked()
            compare(t.windows.full, null)
        }

        function lastFull(t) {
            return t.app.calls.filter(function (c) { return c.kind === "setFullScreen" }).pop().args[0]
        }

        // The service keeps the screen on while it is open.
        function test_the_service_hears_of_the_full_screen() {
            var t = withMilk()
            t.milk.askFull()
            compare(t.app.count("setFullScreen"), 1)
            compare(lastFull(t), true)
            t.milk.askFull()
            compare(t.app.count("setFullScreen"), 2)
            compare(lastFull(t), false)
            // Also when it goes with the big window.
            t.milk.askFull()
            t.windows.big.visible = false
            compare(lastFull(t), false)
        }

        function test_full_screen_goes_with_the_big_window() {
            var t = withMilk()
            t.windows.raised("mini", "")
            t.milk.askFull()
            t.windows.big.visible = false
            compare(t.windows.full, null)
        }

        function test_without_the_big_window_there_is_no_full_screen() {
            var milk = createTemporaryObject(stateMaker, root)
            var t = start({ milk: milk, fullForm: fullForm })
            t.windows.openMini("")
            milk.askFull()
            compare(t.windows.full, null)
        }

        readonly property var screens: [{ virtualX: 0, virtualY: 960, width: 2560, height: 1440 },
                                        { virtualX: 2560, virtualY: 960, width: 2560, height: 1440 },
                                        { virtualX: 2987, virtualY: 0, width: 1536, height: 960 }]

        function start(values) {
            var app = createTemporaryObject(fakeMaker, root, {
                status: JSON.stringify({ song: null, paused: false }) })
            var windows = createTemporaryObject(maker, root, Object.assign(
                { klang: app, bigForm: bigForm, platform: "offscreen" }, values || {}))
            verify(windows, maker.errorString())
            var done = createTemporaryObject(spy, root, { target: windows, signalName: "done" })
            return { app: app, windows: windows, done: done }
        }

        function withBig() {
            var t = start()
            t.windows.openBig()
            tryCompare(t.windows.big, "active", true)
            return t
        }

        function cleanup() {
            // What a test left open must not take the next one's focus.
            wait(20)
        }

        function count(t, kind) { return t.app.count(kind) }

        function test_a_click_opens_the_mini_beside_the_big_window() {
            var t = withBig()
            t.windows.raised("mini", "")
            verify(t.windows.mini)
            verify(t.windows.big)
            tryCompare(t.windows.mini, "visible", true)
            // The big one counts for the service.
            compare(count(t, "setWindowMini"), 0)
            compare(count(t, "raised"), 1)
            compare(t.done.count, 0)
        }

        function test_the_click_point_reaches_the_mini() {
            var t = start({ screens: screens, platform: "wayland" })
            t.windows.openBig()
            t.windows.raised("mini", "10,970")
            verify(t.windows.mini.corner.top)
            verify(t.windows.mini.corner.left)
        }

        function test_a_second_click_closes_only_the_mini() {
            var t = withBig()
            t.windows.raised("mini", "")
            t.windows.raised("mini", "")
            compare(t.windows.mini, null)
            verify(t.windows.big.visible)
            compare(t.done.count, 0)
        }

        function test_escape_closes_only_the_mini() {
            var t = withBig()
            t.windows.raised("mini", "")
            t.windows.mini.closeAsked()
            compare(t.windows.mini, null)
            compare(t.done.count, 0)
        }

        // The press takes the mini's focus, the release asks again.
        function test_the_click_that_took_the_focus_does_not_reopen_it() {
            var t = withBig()
            t.windows.raised("mini", "")
            tryCompare(t.windows.mini, "active", true)
            t.windows.big.requestActivate()
            tryCompare(t.windows.mini, "visible", false)
            t.windows.raised("mini", "")
            compare(t.windows.mini, null)
            compare(t.done.count, 0)
        }

        function test_a_click_elsewhere_closes_only_the_mini() {
            var t = withBig()
            t.windows.raised("mini", "")
            tryCompare(t.windows.mini, "active", true)
            t.windows.big.requestActivate()
            tryCompare(t.windows, "mini", null, 2000)
            compare(t.done.count, 0)
            t.windows.raised("mini", "")
            verify(t.windows.mini)
        }

        function test_open_the_window_raises_the_big_one() {
            var t = withBig()
            var big = t.windows.big
            t.windows.raised("mini", "")
            tryCompare(t.windows.mini, "active", true)
            t.windows.mini.openAsked()
            compare(t.windows.mini, null)
            compare(t.windows.big, big)
            tryCompare(big, "active", true)
            compare(t.done.count, 0)
        }

        function test_show_window_brings_the_big_one() {
            var t = withBig()
            t.windows.raised("mini", "")
            t.windows.raised("window", "")
            compare(t.windows.mini, null)
            verify(t.windows.big.visible)
            compare(t.done.count, 0)
        }

        function test_closing_the_big_window_keeps_the_mini() {
            var t = withBig()
            t.windows.raised("mini", "")
            tryCompare(t.windows.mini, "visible", true)
            t.windows.big.close()
            tryCompare(t.windows, "big", null)
            verify(t.windows.mini.visible)
            compare(t.done.count, 0)
            // A mini alone counts as ever; a mode's scene ends with its window.
            tryVerify(function () { return count(t, "setWindowMini") === 1 })
            compare(count(t, "toQueue"), 1)
            t.windows.raised("mini", "")
            compare(t.done.count, 1)
        }

        function test_alone_the_second_click_ends_the_program() {
            var t = start()
            t.windows.openMini("")
            compare(count(t, "setWindowMini"), 1)
            compare(count(t, "start"), 1)
            t.windows.raised("mini", "")
            compare(t.done.count, 1)
        }

        function test_alone_open_the_window_turns_into_the_big_one() {
            var t = start()
            t.windows.openMini("")
            t.windows.mini.openAsked()
            verify(t.windows.big)
            compare(t.windows.mini, null)
            compare(count(t, "setWindowActive"), 1)
            compare(t.done.count, 0)
        }

        function test_on_wayland_the_compositor_picks_the_screen() {
            var t = start({ screens: screens, platform: "wayland" })
            var placed = t.windows.placement("4500,20")
            verify(!("screen" in placed))
            verify(placed.corner.top)
        }

        function test_elsewhere_the_screen_of_the_point_or_none() {
            var t = start({ screens: screens, platform: "xcb" })
            compare(t.windows.placement("4500,20").screen, screens[2])
            verify(!("screen" in t.windows.placement("9000,9000")))
        }

        function test_the_layer_shell_form_takes_the_active_screen() {
            var component = Qt.createComponent(Qt.resolvedUrl("../MiniCorner.qml"))
            if (component.status !== Component.Ready) {
                skip("no layer shell here: " + component.errorString())
            }
            var app = createTemporaryObject(fakeMaker, root, {})
            var window = createTemporaryObject(component, root, { klang: app, wholeWaitMs: 10 })
            verify(window, component.errorString())
            tryCompare(window, "visible", true)
            verify(window.onActiveScreen)
        }
    }
}
