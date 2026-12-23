import QtQuick
import QtCore
import Kante
import org.shrippen.klang
import "mini.js" as Mini

// klang's window program: one link to the service, and one window at a time in front of it,
// the big one (`Main.qml`) or the miniplayer (`--mini`, `--at x,y`: the click in the panel).
//
//   click in the panel ──▶ mini ── "Open window" ──▶ big          (never back)
//
// Screenshot of the miniplayer, only in a build with the feature `demo`:
// --demo --mini --shot out.png [--wait ms]
QtObject {
    id: root

    readonly property var args: Qt.application.arguments
    function option(name) {
        var i = args.indexOf(name)
        return i >= 0 && i + 1 < args.length ? args[i + 1] : ""
    }

    /** The window that is open; the other is null. */
    property var big: null
    property var mini: null

    property list<QtObject> parts: [
        KlangApp {
            id: klang
            onRaiseAsked: function (show) { root.raised(show) }
            onQuitAsked: Qt.quit()
        },
        // The person's choice of look, as `Main.qml` keeps it.
        Settings {
            id: ui
            category: "ui"
            property int style: KanteStyle.Kind.Kante
        },
        // The player's levels arrive about 43 times a second; polling at 30 Hz keeps up.
        Timer {
            interval: 33
            running: true
            repeat: true
            onTriggered: klang.poll()
        },
        // A click on the panel may take the mini's focus and ask for it again on release: the
        // program stays for that long, to answer and open nothing.
        Timer {
            id: linger
            interval: 400
            onTriggered: {
                if (!root.big) {
                    Qt.quit()
                }
            }
        },
        Timer {
            id: shot
            interval: Number(root.option("--wait") || "4000")
            onTriggered: root.mini.contentItem.grabToImage(function (result) {
                result.saveToFile(root.option("--shot"))
                Qt.quit()
            })
        }
    ]

    property Component bigForm: Component { Main {} }
    property Component miniForm: Component { MiniWindow {} }

    // The service asks: a click in the panel, or somebody wants the window.
    function raised(show) {
        if (big) {
            // Closed, this program is about to end: unanswered, klangd gives its place to the
            // klang started just now.
            if (!big.visible) {
                return
            }
            klang.raised()
            big.show()
            big.raise()
            big.requestActivate()
            return
        }
        klang.raised()
        if (show === "window") {
            openBig()
            return
        }
        // The second click closes.
        Qt.quit()
    }

    // The big window first, then the mini goes: without a window Qt would quit.
    function openBig() {
        linger.stop()
        big = bigForm.createObject(root, { klang: klang })
        if (!big) {
            console.error("the window does not load:\n" + bigForm.errorString())
            Qt.callLater(Qt.exit, 1)
            return
        }
        big.requestActivate()
        if (mini) {
            // Until it is in front.
            klang.setWindowActive(big.active)
            mini.destroy()
            mini = null
        }
    }

    function openMini() {
        KanteStyle.kind = ui.style
        var corner = Mini.corner(Mini.point(option("--at")), Qt.application.screens)
        var values = { klang: klang, corner: corner, screen: Qt.application.screens[corner.screen] }
        mini = layered(values) || miniForm.createObject(root, values)
        if (!mini) {
            console.error("the miniplayer does not load:\n" + miniForm.errorString())
            Qt.callLater(Qt.exit, 1)
            return
        }
        mini.openAsked.connect(openBig)
        mini.closeAsked.connect(Qt.quit)
        // The program stays a moment, see `linger`.
        mini.abandoned.connect(linger.start)

        klang.setWindowMini()
        klang.start()
        if (klang.demoBuild && option("--shot") !== "") {
            shot.start()
        }
    }

    // On Wayland the mini anchors itself; null elsewhere, or without layer-shell-qt.
    function layered(values) {
        if (Qt.platform.pluginName !== "wayland") {
            return null
        }
        var component = Qt.createComponent(Qt.resolvedUrl("MiniCorner.qml"))
        if (component.status !== Component.Ready) {
            console.warn("no layer shell: " + component.errorString())
            return null
        }
        return component.createObject(root, values)
    }

    Component.onCompleted: args.indexOf("--mini") >= 0 ? openMini() : openBig()
}
