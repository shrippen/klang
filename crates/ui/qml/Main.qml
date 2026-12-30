import QtQuick
import QtCore
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "modes.js" as Modes
import "theme.js" as Theme

// klang's window: the everyday player ("Jetzt") or one mode fills it (`ShellWindow.qml` leads
// from one to the other). None of the modes is a list of songs. `App.qml` opens it.
//
// Screenshot mode, only in a build with the feature `demo` (klang.demoBuild):
// --demo --shot out.png [--mode wetter] [--kind 0|1|2|3] [--width W --height H] [--wait ms] [--bar]
ShellWindow {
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
    // The player first, then the modes in their order, from modes/modes.yaml (build.rs
    // makes modes.js). `file` is the page under modes/.
    modes: [{ id: "jetzt", file: "../PlayerPage", de: "Jetzt", en: "Now playing" }].concat(Modes.modes)

    Settings {
        id: ui
        location: root.klang.memoryFile
        category: "ui"
        property string mode: "jetzt"
        property string display: "wave"
        property string visual: "night"
        property bool translation: true
        property bool pronunciation: true
        property string albumFilters: ""
    }
    property alias uiDisplay: ui.display
    property alias uiVisual: ui.visual
    milk: MilkdropState { memoryFile: root.klang.memoryFile }
    // The miniplayer shows Milkdrop where this window does.
    VisualMirror { target: root.milk; value: ui.visual; when: !!root.milk }
    // What stands under the lyrics' lines (LyricsView).
    property alias uiTranslation: ui.translation
    property alias uiPronunciation: ui.pronunciation
    // The album filters kept (AlbumsTab), as JSON.
    property alias uiAlbumFilters: ui.albumFilters
    // The style choice shown (`theme.js`); `Windows.qml` colours "own".
    readonly property int look: arg("--kind", "") !== "" ? Number(arg("--kind", "1"))
        : Theme.look((JSON.parse(klang.settings).theme || {}).style)
    Binding { target: KanteStyle; property: "kind"; value: Theme.kind(root.look) }

    // A screenshot or perf run (demo builds only): it ends with an exit code.
    testRun: arg("--shot", "") !== "" || arg("--perf", "") !== ""
    wanted: arg("--mode", "")
    // Pictures of a mode stay without its bar unless one is asked for; frames are counted
    // without it.
    bars: !testRun ? ModeBar.Policy.Auto
        : arg("--shot", "") !== "" && args.indexOf("--bar") >= 0 ? ModeBar.Policy.Pinned : ModeBar.Policy.Hidden
    onModeChanged: ui.mode = mode

    Component.onCompleted: {
        // `--mode settings` shows the settings over the last mode (for screenshots).
        var settings = arg("--mode", "") === "settings"
        begin(settings ? ui.mode : arg("--mode", ui.mode))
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
