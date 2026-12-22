import QtQuick
import QtCore
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import org.shrippen.klang
import "lang.js" as Lang
import "modes.js" as Modes

// klang's window: the everyday player ("Jetzt") or one mode fills it, the drawer switches and
// opens the settings they share. None of the modes is a list of songs.
//
// Screenshot mode, only in a build with the feature `demo` (klang.demoBuild):
// --demo --shot out.png [--mode wetter] [--kind 0|1|2] [--width W --height H] [--wait ms]
Kirigami.ApplicationWindow {
    id: root
    width: Number(arg("--width", "1100"))
    height: Number(arg("--height", "760"))
    minimumWidth: Kirigami.Units.gridUnit * 24
    minimumHeight: Kirigami.Units.gridUnit * 22
    visible: true
    title: "klang"

    readonly property var args: Qt.application.arguments
    function arg(name, fallback) {
        if (!klang.demoBuild) {
            return fallback
        }
        var i = args.indexOf(name)
        return i >= 0 && i + 1 < args.length ? args[i + 1] : fallback
    }
    function t(de, en) { return Lang.t(de, en) }

    // The player first, then the modes in the drawer's order, from modes/modes.yaml (build.rs
    // makes modes.js). `file` is the page under modes/.
    readonly property var modes: [{ id: "jetzt", file: "../PlayerPage", de: "Jetzt", en: "Now playing" }].concat(Modes.modes)

    Settings {
        id: ui
        category: "ui"
        property string mode: "jetzt"
        property int style: KanteStyle.Kind.Kante
    }
    property alias uiStyle: ui.style
    readonly property int styleKind: arg("--kind", "") !== "" ? Number(arg("--kind", "1")) : ui.style
    Binding { target: KanteStyle; property: "kind"; value: root.styleKind }

    KlangApp {
        id: klang
        onRaiseAsked: {
            // Closed, this program is about to end: unanswered, klangd gives its place to the
            // klang started just now.
            if (!root.visible) {
                return
            }
            klang.raised()
            root.show()
            root.raise()
            root.requestActivate()
        }
        onQuitAsked: Qt.quit()
    }

    // Ends klang with its service; closing the window alone lets the music play on.
    function quit() {
        klang.quit()
        Qt.quit()
    }

    QuitKey {
        window: root
        onActivated: root.quit()
    }

    // The player's levels arrive about 43 times a second; polling at 30 Hz keeps up.
    Timer {
        interval: 33
        running: true
        repeat: true
        onTriggered: klang.poll()
    }

    // A screenshot or perf run (demo builds only): it ends with an exit code.
    function testRun() { return arg("--shot", "") !== "" || arg("--perf", "") !== "" }

    function modeOf(id) {
        for (var i = 0; i < modes.length; i++) {
            if (modes[i].id === id) {
                return modes[i]
            }
        }
        return modes[0]
    }

    function openMode(id) {
        var mode = modeOf(id)
        // A screenshot or perf run of a mode asked for that does not exist must not measure
        // another. (The last mode remembered may be one this build lacks: that falls back.)
        if (mode.id !== id && id === arg("--mode", "") && testRun()) {
            console.error("mode " + id + " does not exist")
            Qt.callLater(Qt.exit, 1)
            return
        }
        ui.mode = mode.id
        pageStack.clear()

        // Load the page by hand: pageStack.push(url) swallows a QML error and shows nothing.
        var url = Qt.resolvedUrl("modes/" + mode.file + ".qml")
        var component = Qt.createComponent(url)
        if (component.status === Component.Loading) {
            component.statusChanged.connect(function () { pushMode(component, mode) })
            return
        }
        pushMode(component, mode)
    }

    function pushMode(component, mode) {
        if (component.status === Component.Loading) {
            return
        }
        if (component.status === Component.Error) {
            showModeError(mode, component.errorString())
            return
        }
        pageStack.push(component, { app: klang, window: root })
    }

    // Tells the person which mode failed and why; screenshot and perf runs stop with exit
    // code 1 instead of waiting for a page that never comes (tools/modes-check.sh).
    function showModeError(mode, message) {
        console.error("mode " + mode.id + " does not load:\n" + message)
        pageStack.push(modeError, { title: root.t(mode.de, mode.en), message: message })
        if (testRun()) {
            Qt.callLater(Qt.exit, 1)
        }
    }

    Component {
        id: modeError
        Kirigami.Page {
            property string message
            KanteEmptyState {
                anchors.centerIn: parent
                width: Math.min(parent.width, Kirigami.Units.gridUnit * 30)
                title: root.t("Dieser Modus lässt sich nicht laden", "This mode does not load")
                text: message
            }
        }
    }

    function openSettings() {
        pageStack.push(Qt.resolvedUrl("SettingsPage.qml"), { app: klang, window: root })
    }

    globalDrawer: ModeDrawer {
        modes: root.modes
        current: ui.mode
        more: [settingsAction]
        onPicked: function (id) { root.openMode(id) }
        onQuitPicked: root.quit()
    }

    Kirigami.Action {
        id: settingsAction
        text: root.t("Einstellungen", "Settings")
        icon.name: "settings-configure"
        onTriggered: root.openSettings()
    }

    // The core tells a new song on the desktop only while this window is not in front.
    onActiveChanged: klang.setWindowActive(active)

    Component.onCompleted: {
        pageStack.columnView.columnResizeMode = Kirigami.ColumnView.SingleColumn
        pageStack.interactive = false
        klang.start()
        // `--mode settings` shows the settings over the last mode (for screenshots).
        var settings = arg("--mode", "") === "settings"
        openMode(settings ? ui.mode : arg("--mode", ui.mode))
        if (settings) {
            openSettings()
        }
        if (arg("--perf", "") !== "") {
            perfStart.start()
        }
        if (arg("--shot", "") !== "") {
            shotTimer.start()
        }
    }

    // `--perf <s>`: after a 3 s settle, counts frames for <s> seconds, prints
    // "perf: fps=<n> worst-ms=<n> frames=<n>" and quits (tools/perf.sh reads it).
    property real perfLast: 0
    property real perfWorst: 0
    property int perfFrames: 0
    property bool perfOn: false
    onFrameSwapped: {
        if (!perfOn) {
            return
        }
        const now = Date.now()
        if (perfLast > 0) {
            perfWorst = Math.max(perfWorst, now - perfLast)
        }
        perfLast = now
        perfFrames++
    }
    Timer {
        id: perfStart
        interval: 3000
        onTriggered: {
            root.perfOn = true
            perfStop.start()
        }
    }
    Timer {
        id: perfStop
        interval: Number(root.arg("--perf", "0")) * 1000
        onTriggered: {
            const seconds = interval / 1000
            console.warn("perf: fps=" + (root.perfFrames / seconds).toFixed(1)
                + " worst-ms=" + root.perfWorst + " frames=" + root.perfFrames)
            Qt.quit()
        }
    }

    // Takes the screenshot once the mode has loaded and moved for a while, then quits.
    Timer {
        id: shotTimer
        interval: Number(root.arg("--wait", "4000"))
        onTriggered: root.pageStack.grabToImage(function (result) {
            result.saveToFile(root.arg("--shot", "shot.png"))
            Qt.quit()
        })
    }
}
