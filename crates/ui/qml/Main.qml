import QtQuick
import QtCore
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import org.shrippen.klang
import "lang.js" as Lang

// klang's window: one mode fills it, the drawer switches modes and opens the settings every
// mode shares. None of the modes is a list of songs.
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

    // The modes in the drawer's order. `file` is the page under modes/.
    readonly property var modes: [
        { id: "wetter", file: "Wetter", de: "Wetter", en: "Weather" },
        { id: "garten", file: "Garten", de: "Garten", en: "Garden" },
        { id: "fenster", file: "Fenster", de: "Offene Fenster", en: "Open windows" },
        { id: "bohrkern", file: "Bohrkern", de: "Bohrkern", en: "Core sample" },
        { id: "feuer", file: "Feuer", de: "Feuer", en: "Fire" },
        { id: "satz", file: "Satz", de: "Ein Satz", en: "One sentence" },
        { id: "puls", file: "Puls", de: "Puls", en: "Pulse" },
        { id: "dieeine", file: "DieEine", de: "Die Eine", en: "The one" },
        { id: "bruecke", file: "Bruecke", de: "Brücke", en: "Bridge" },
        { id: "klangkarte", file: "Klangkarte", de: "Klangkarte", en: "Sound map" },
        { id: "lauschen", file: "Lauschen", de: "Lauschen", en: "Listening in" },
        { id: "treppenhaus", file: "Treppenhaus", de: "Treppenhaus", en: "Stairwell" },
        { id: "flur", file: "Flur", de: "Flur der Jahre", en: "Hall of years" },
        { id: "funkpeilung", file: "Funkpeilung", de: "Funkpeilung", en: "Radio direction finder" },
        { id: "schaerfe", file: "Schaerfe", de: "Schärfe", en: "Focus" },
        { id: "tusche", file: "Tusche", de: "Tusche", en: "Ink" },
        { id: "sternbild", file: "Sternbild", de: "Sternbild", en: "Constellation" },
        { id: "pendel", file: "Pendel", de: "Pendelwelle", en: "Pendulum wave" },
        { id: "haut", file: "Haut", de: "Hautmusik", en: "Skin music" },
        { id: "dirigent", file: "Dirigent", de: "Dirigent", en: "Conductor" },
        { id: "ouija", file: "Ouija", de: "Ouija", en: "Ouija" },
        { id: "warp", file: "Warp", de: "Warpsprung", en: "Warp jump" },
        { id: "bildhoeren", file: "Bildhoeren", de: "Bildhören", en: "Picture listening" },
        { id: "echolot", file: "Echolot", de: "Echolot", en: "Sonar" },
        { id: "bonsai", file: "Bonsai", de: "Bonsai", en: "Bonsai" },
        { id: "haiku", file: "Haiku", de: "Haiku", en: "Haiku" },
        { id: "deck", file: "Deck", de: "Deck", en: "Deck" },
        { id: "geiger", file: "Geiger", de: "Geigerzähler", en: "Geiger counter" },
        { id: "webstuhl", file: "Webstuhl", de: "Webstuhl", en: "Loom" },
        { id: "atemzug", file: "Atemzug", de: "Atemzug", en: "Breath" },
        { id: "fahrzeit", file: "Fahrzeit", de: "Fahrzeit", en: "Journey time" }
    ]

    Settings {
        id: ui
        category: "ui"
        property string mode: "wetter"
        property int style: KanteStyle.Kind.Kante
    }
    property alias uiStyle: ui.style
    readonly property int styleKind: arg("--kind", "") !== "" ? Number(arg("--kind", "1")) : ui.style
    Binding { target: KanteStyle; property: "kind"; value: root.styleKind }

    KlangApp { id: klang }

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

    globalDrawer: Kirigami.GlobalDrawer {
        title: "klang"
        isMenu: false
        modal: true
        collapsible: false
        actions: root.modes.map(function (mode) {
            return drawerAction.createObject(root, { mode: mode })
        }).concat([settingsAction])
    }

    Component {
        id: drawerAction
        Kirigami.Action {
            property var mode
            text: root.t(mode.de, mode.en)
            checkable: true
            checked: ui.mode === mode.id
            onTriggered: root.openMode(mode.id)
        }
    }

    Kirigami.Action {
        id: settingsAction
        text: root.t("Einstellungen", "Settings")
        icon.name: "settings-configure"
        onTriggered: root.openSettings()
    }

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
