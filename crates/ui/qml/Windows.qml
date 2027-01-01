import QtQuick
import Kante
import "mini.js" as Mini
import "theme.js" as Theme

// The windows of klang's window program, on one `KlangApp`: the big one, the miniplayer, or
// both. The program ends (`done`) when a mini without a big window closes.
//
//   click in the panel ──▶ mini opens or closes, the big window stays as it is
//   "Open the window", `Show` window ──▶ big comes, mini goes
//   big closed while the mini is open ──▶ mini stays
//   Milkdrop asks (`milk.fullAsked`) ──▶ full screen comes over the big one, or goes
QtObject {
    id: windows

    /** The KlangApp object. */
    property var klang
    property Component bigForm
    /** MilkdropState, for both windows; null: the big one makes its own. */
    property var milk: null
    property Component miniForm: Component { MiniWindow {} }
    property Component fullForm: Component { MilkdropWindow {} }
    property string platform: Qt.platform.pluginName
    property var screens: Qt.application.screens
    /** The style choice for a mini alone (`theme.js`); the big window sets its own. */
    property int style: Theme.KANTE

    /** The open ones, or null. */
    property var big: null
    property var mini: null
    /** Milkdrop's full screen. */
    property var full: null

    /** The style choice that shows: the big window's while there is one. */
    readonly property int look: big && big.look !== undefined ? big.look : style

    /** Nothing is left open. */
    signal done()
    /** A window did not load, and there is no other. */
    signal failed()

    /** Over which a mode's scene blends back, as `SCENE_FADE_S` in the service. */
    readonly property real sceneFadeS: 1.5

    property list<QtObject> parts: [
        // The colours of the style "own", for both windows.
        OwnTheme {
            app: windows.klang
            chosen: windows.look === Theme.OWN
            seen: (!!windows.big && windows.big.visible && windows.big.visibility !== Window.Minimized)
                || (!!windows.mini && windows.mini.visible)
        },
        // A click on the panel may take the mini's focus and ask for it again on release:
        // the hidden mini stays for that long, so the click closes it.
        Timer {
            id: linger
            interval: 400
            onTriggered: windows.closeMini()
        },
        Connections {
            target: windows.big
            function onVisibleChanged() {
                if (!windows.big.visible) {
                    windows.closeFull()
                    windows.bigClosed()
                }
            }
        },
        Connections {
            target: windows.milk
            function onFullAsked() { windows.turnFull() }
        }
    ]

    // The service asks: a click in the panel, or somebody wants the window.
    function raised(show, at) {
        // Closed, this program is about to end: unanswered, klangd gives its place to the
        // klang started just now.
        if (big && !big.visible) {
            return
        }
        klang.raised()
        if (show === "window") {
            openBig()
            return
        }
        // The second click closes.
        if (mini || !big) {
            closeMini()
            return
        }
        openMini(at)
    }

    // The big window first, then the mini goes: without a window Qt would quit, and the
    // focus to hand on is the mini's.
    function openBig() {
        linger.stop()
        var gone = mini
        mini = null
        if (big) {
            front()
        } else {
            big = bigForm.createObject(windows, milk ? { klang: klang, milk: milk } : { klang: klang })
            if (!big) {
                console.error("the window does not load:\n" + bigForm.errorString())
                failed()
                return
            }
            big.requestActivate()
            if (gone) {
                // Until it is in front.
                klang.setWindowActive(big.active)
            }
        }
        if (gone) {
            gone.destroy()
        }
    }

    function openHeadphones() {
        openBig()
        if (big) {
            big.openSettings("headphones")
        }
    }

    function front() {
        // show() would take a maximised window back to its normal size.
        if (big.visibility !== Window.Maximized && big.visibility !== Window.FullScreen) {
            big.show()
        }
        big.raise()
        big.requestActivate()
    }

    // `at`: the click as "x,y", empty if unknown.
    function openMini(at) {
        linger.stop()
        if (!big) {
            KanteStyle.kind = Theme.kind(style)
        }
        var values = placement(at)
        values.klang = klang
        values.milk = milk
        var made = layered(values) || miniForm.createObject(windows, values)
        if (!made) {
            console.error("the miniplayer does not load:\n" + miniForm.errorString())
            if (!big) {
                failed()
            }
            return
        }
        mini = made
        made.openAsked.connect(openBig)
        made.headphonesAsked.connect(openHeadphones)
        made.closeAsked.connect(closeMini)
        made.abandoned.connect(function () {
            if (made === windows.mini) {
                linger.start()
            }
        })
        // Beside the big window that one counts for the service.
        if (!big) {
            klang.setWindowMini()
            klang.start()
        }
    }

    function closeMini() {
        linger.stop()
        if (!big) {
            done()
            return
        }
        if (mini) {
            var gone = mini
            mini = null
            gone.visible = false
            gone.destroy()
        }
    }

    // The full screen belongs to the big window: over it, on its screen.
    function turnFull() {
        if (full) {
            closeFull()
            big.requestActivate()
            return
        }
        if (!big || !big.visible) {
            return
        }
        var made = fullForm.createObject(windows, { klang: klang, milk: milk })
        if (!made) {
            console.error("the full screen does not load:\n" + fullForm.errorString())
            return
        }
        full = made
        made.closeAsked.connect(closeFull)
        made.screen = big.screen
        made.showFullScreen()
        made.requestActivate()
        // klangd keeps the screen on while music plays.
        klang.setFullScreen(true)
    }

    function closeFull() {
        if (full) {
            var gone = full
            full = null
            gone.visible = false
            gone.destroy()
            klang.setFullScreen(false)
        }
    }

    function bigClosed() {
        // Without a mini to be seen the program ends with it.
        if (!mini || !mini.visible) {
            return
        }
        // The mini keeps the look the big one had.
        style = look
        big.destroy()
        big = null
        // What the service does when a window leaves; this one stays.
        klang.toQueue(sceneFadeS)
        // Later: the closed window may still say that it lost the focus.
        Qt.callLater(miniAlone)
    }

    function miniAlone() {
        if (mini && !big) {
            klang.setWindowMini()
        }
    }

    // The mini's corner, and its screen where klang may choose it.
    function placement(at) {
        var corner = Mini.corner(Mini.point(at), screens)
        var values = { corner: corner }
        // On Wayland the compositor picks the screen the pointer is on. Without a screen Qt
        // takes the primary one.
        if (platform !== "wayland" && corner.screen >= 0) {
            values.screen = screens[corner.screen]
        }
        return values
    }

    // On Wayland the mini anchors itself; null elsewhere, or without layer-shell-qt.
    function layered(values) {
        if (platform !== "wayland") {
            return null
        }
        var component = Qt.createComponent(Qt.resolvedUrl("MiniCorner.qml"))
        if (component.status !== Component.Ready) {
            console.warn("no layer shell: " + component.errorString())
            return null
        }
        return component.createObject(windows, values)
    }
}
